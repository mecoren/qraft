//! 设置浮层：主题 / 字体 / 通用 / 工具 / 快捷键。

use rune::{Curve, Cx, Easing, El, FileDialogOptions, ScrollSpec, Transition, col, row};
use rune_kit::{
    Kit, ScrollBar as _, SegmentedControl, Select, ShortcutRecorder, ShortcutRecorderState, Switch,
    TextInput, shortcut_error_message,
};

use crate::app::{QraftApp, SettingsSection};
use crate::catalog::{self, icons};
use crate::i18n::{Lang, bi};
use crate::prefs;
use crate::theme::{PaletteId, Theme, parse_accent};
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
    let max_height = ui::overlay_max_height(window_height);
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

    let mut nav = col().w(208.0).h_full().gap(2.0).padding(8.0);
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
                    theme.foreground
                } else {
                    theme.muted_foreground
                },
            ))
            .child(
                rune::text(if lang.is_zh() { zh } else { en })
                    .font(if active {
                        ui::body_medium()
                    } else {
                        ui::body()
                    })
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.ink_2
                    }),
            );
        if active {
            item = item.fill(ui::active_fill(theme));
        }
        item = ui::interactive_row(item, theme, 6.0)
            .key(format!("settings-nav-{zh}"))
            .role("button")
            .label(bi(lang, zh, en).to_string())
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut QraftApp| app.settings_section = section);
        if active {
            item = item
                .current(rune::Current::Page)
                .border_sides([0.0, 0.0, 0.0, 2.0], theme.primary);
        }
        nav = nav.child(item);
    }

    let content = match app.settings_section {
        SettingsSection::Theme => theme_section(app, theme, kit, lang),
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
                .scroll_edge_fade(16.0)
                .child(
                    col().w_full().padding(20.0).child(
                        col()
                            .w_full()
                            .padding(22.0)
                            .radius(14.0)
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
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(glyph(&icons::Settings, 16.0, theme.muted_foreground))
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            rune::text(bi(lang, "设置", "Settings"))
                                .font(ui::title())
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(bi(
                                lang,
                                "改动即时生效并保存到 prefs.json",
                                "Changes apply instantly and save to prefs.json",
                            ))
                            .font(ui::small())
                            .color(theme.muted_foreground),
                        ),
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
                .radius(6.0)
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .help(bi(lang, "关闭", "Close"))
                .on_press(|app: &mut QraftApp| app.close_overlay())
                .child(glyph(&icons::X, 14.0, theme.muted_foreground)),
        );

    let surface = col()
        .key("settings")
        .w(width)
        .h(height)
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
        .pt(ui::TITLEBAR_HEIGHT)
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

/// 颜色转展示用 `#RRGGBB`（忽略透明度）。
fn hex_label(color: rune::Color) -> String {
    color
        .hex()
        .chars()
        .take(7)
        .collect::<String>()
        .to_uppercase()
}

fn theme_card(
    app: &QraftApp,
    theme: &Theme,
    palette: PaletteId,
    zh: &'static str,
    en: &'static str,
    lang: Lang,
) -> El {
    let selected = app.palette == palette;
    let label = bi(lang, zh, en).to_string();
    let preview = match palette {
        PaletteId::System => (
            Theme::build(PaletteId::Obsidian, true, None).primary,
            Theme::build(PaletteId::Daylight, false, None).background,
        ),
        PaletteId::Custom => {
            let custom = parse_accent(&app.accent_input.text).or(app.custom_accent);
            let preview = Theme::build(PaletteId::Custom, true, custom);
            (preview.primary, preview.background)
        }
        other => {
            let preview = Theme::build(other, true, None);
            (preview.primary, preview.background)
        }
    };
    let mut label_row = row().w_full().items_center().gap(6.0).child(
        rune::text(label.clone())
            .font(ui::small_medium())
            .color(if selected {
                theme.foreground
            } else {
                theme.ink_2
            })
            .grow(1.0)
            .truncate(),
    );
    if selected {
        label_row = label_row.child(glyph(&icons::Check, 12.0, theme.primary));
    }
    col()
        .key(format!("palette-{}", palette.as_str()))
        .role("button")
        .label(label)
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .w_full()
        .gap(8.0)
        .padding(10.0)
        .radius(10.0)
        .fill(if selected {
            theme.primary.alpha(0.08)
        } else {
            theme.card
        })
        .border(
            if selected { 1.5 } else { 1.0 },
            if selected {
                theme.primary
            } else {
                theme.border
            },
        )
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.04))
        .press(theme.foreground.alpha(0.08))
        .on_press(move |app: &mut QraftApp| app.set_palette(palette))
        .child(
            row()
                .w_full()
                .h(30.0)
                .gap(4.0)
                .child(
                    rune::el()
                        .w(38.0)
                        .h_full()
                        .radius(6.0)
                        .fill(preview.0)
                        .border(1.0, theme.border),
                )
                .child(
                    rune::el()
                        .grow(1.0)
                        .h_full()
                        .radius(6.0)
                        .fill(preview.1)
                        .border(1.0, theme.border),
                ),
        )
        .child(label_row)
}

fn theme_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let palettes = [
        (PaletteId::System, "跟随系统", "System"),
        (PaletteId::Obsidian, "黑曜石", "Obsidian"),
        (PaletteId::DeepSea, "深海", "Deep Sea"),
        (PaletteId::Twilight, "暮光", "Twilight"),
        (PaletteId::EmeraldNight, "翡翠夜", "Emerald Night"),
        (PaletteId::Daylight, "日光", "Daylight"),
        (PaletteId::Custom, "自定义", "Custom"),
    ];
    let mut grid = col().w_full().equal_columns(3).gap(8.0);
    for (palette, zh, en) in palettes {
        grid = grid.child(theme_card(app, theme, palette, zh, en, lang));
    }

    let tokens = [
        ("画布 Canvas", theme.background),
        ("表面 Surface 1", theme.card),
        ("抬升 Surface 2", theme.surface_2),
        ("主文本 Ink", theme.foreground),
        ("次文本 Ink 2", theme.ink_2),
        ("弱文本 Ink 3", theme.ink_3),
        ("强调 Accent", theme.primary),
        ("强调文本 Accent Ink", theme.accent_ink),
        ("紧急 Urgent", theme.destructive),
        ("警告 Warn", theme.warning),
        ("正常 Ok", theme.success),
    ];
    let mut swatches = col().w_full().equal_columns(2).gap(8.0);
    for (name, color) in tokens {
        swatches = swatches.child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .h(24.0)
                .child(
                    rune::el()
                        .size(16.0, 16.0)
                        .radius(5.0)
                        .fill(color)
                        .border(1.0, theme.border),
                )
                .child(
                    rune::text(name.to_string())
                        .font(ui::small())
                        .color(theme.ink_2)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    rune::text(hex_label(color))
                        .font(ui::code())
                        .color(theme.ink_3),
                ),
        );
    }

    let hint = bi(
        lang,
        "7 档主题：System / 5 套预设 / Custom；Custom 支持自定义强调色与预设色块",
        "Seven themes: System / five presets / Custom; Custom accepts a custom accent and preset swatches",
    );

    let mut content = col()
        .key("settings-theme")
        .w_full()
        .gap(16.0)
        .child(section_heading(bi(lang, "主题", "Theme"), hint, theme))
        .child(grid);

    if app.palette == PaletteId::Custom {
        let mut presets = col().w_full().equal_columns(6).gap(6.0);
        for (index, preset) in [
            "#3B82F6", "#4E8CFF", "#8B5CF6", "#06B6D4", "#10B981", "#84CC16", "#F59E0B", "#F97316",
            "#F43F5E", "#EC4899", "#64748B", "#EF4444",
        ]
        .into_iter()
        .enumerate()
        {
            let chosen = parse_accent(&app.accent_input.text)
                .is_some_and(|color| color.hex()[..7].eq_ignore_ascii_case(preset));
            let value = preset.to_string();
            presets = presets.child(
                rune::el()
                    .key(format!("accent-preset-{index}"))
                    .role("button")
                    .label(format!(
                        "{} {preset}",
                        bi(lang, "预设强调色", "Accent preset")
                    ))
                    .checked(chosen)
                    .focusable(true)
                    .press_on_return()
                    .size(26.0, 26.0)
                    .radius(7.0)
                    .fill(rune::theme::hex(preset).unwrap_or(theme.primary))
                    .border(
                        if chosen { 2.0 } else { 1.0 },
                        if chosen {
                            theme.foreground
                        } else {
                            theme.border
                        },
                    )
                    .cursor(rune::Cursor::Pointer)
                    .hover(theme.foreground.alpha(0.12))
                    .on_press(move |app: &mut QraftApp| {
                        app.accent_input = rune::TextEdit::new(value.clone());
                        app.accent_invalid = !app.set_custom_accent(&value);
                    }),
            );
        }
        let input = TextInput::new(&app.accent_input)
            .width(Some(128.0))
            .height(30.0)
            .label(bi(lang, "自定义强调色 HEX", "Custom accent HEX").to_string())
            .placeholder("#RRGGBB".to_string())
            .invalid(app.accent_invalid)
            .on_change(|app: &mut QraftApp, _tx: &mut rune::Tx| {
                let value = app.accent_input.text.clone();
                app.accent_invalid = !app.set_custom_accent(&value);
            })
            .build(kit)
            .key("custom-accent-input");
        let feedback = if app.accent_invalid {
            rune::text(bi(
                lang,
                "请输入 #RRGGBB 格式的十六进制颜色",
                "Enter a #RRGGBB hex color",
            ))
            .font(ui::small())
            .color(theme.destructive)
        } else {
            rune::text(bi(
                lang,
                "驱动主按钮、焦点环、侧栏选中与强调文本",
                "Drives primary actions, focus rings, sidebar selection and accent text",
            ))
            .font(ui::small())
            .color(theme.muted_foreground)
        };
        content = content.child(
            col()
                .key("custom-accent-panel")
                .w_full()
                .gap(10.0)
                .padding(12.0)
                .radius(10.0)
                .fill(theme.card)
                .border(1.0, theme.border)
                .child(
                    rune::text(bi(lang, "自定义强调色", "Custom accent"))
                        .font(ui::label())
                        .color(theme.foreground),
                )
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(10.0)
                        .child(input)
                        .child(feedback),
                )
                .child(presets),
        );
    }

    content
        .child(
            col()
                .w_full()
                .gap(10.0)
                .child(
                    rune::text(bi(lang, "颜色系统", "Color system"))
                        .font(ui::label())
                        .color(theme.foreground),
                )
                .child(swatches),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    rune::text(bi(lang, "圆角与间距", "Radius and spacing"))
                        .font(ui::label())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "chip 6 · row-icon 7 · panel 14 · tabbar capsule；gutter 16 · row-v 10 · group-gap 22",
                        "chip 6 · row-icon 7 · panel 14 · tabbar capsule; gutter 16 · row-v 10 · group-gap 22",
                    ))
                    .font(ui::small())
                    .color(theme.ink_2)
                    .wrap(),
                ),
        )
}

fn font_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang, layers: &mut Vec<El>) -> El {
    let system_fonts = crate::fonts::list_system_fonts();
    let mut ui_values: Vec<String> = vec![String::new()];
    for family in &system_fonts {
        if !ui_values.iter().any(|value| value == family) {
            ui_values.push(family.clone());
        }
    }
    if !app.prefs.font_family.is_empty() && !ui_values.contains(&app.prefs.font_family) {
        ui_values.push(app.prefs.font_family.clone());
    }
    let ui_labels: Vec<String> = ui_values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            if index == 0 {
                bi(lang, "系统默认（Segoe UI）", "System default (Segoe UI)").to_string()
            } else {
                value.clone()
            }
        })
        .collect();

    let mut code_values: Vec<String> = vec![String::new()];
    for family in &system_fonts {
        if crate::fonts::is_monospace_family(family)
            && !code_values.iter().any(|value| value == family)
        {
            code_values.push(family.clone());
        }
    }
    if code_values.len() == 1 {
        for fallback in ["Cascadia Code", "Consolas", "JetBrains Mono", "Fira Code"] {
            code_values.push(fallback.to_string());
        }
    }
    if !app.prefs.code_font_family.is_empty() && !code_values.contains(&app.prefs.code_font_family)
    {
        code_values.push(app.prefs.code_font_family.clone());
    }
    let code_labels: Vec<String> = code_values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            if index == 0 {
                bi(
                    lang,
                    "系统默认（Cascadia Code）",
                    "System default (Cascadia Code)",
                )
                .to_string()
            } else {
                value.clone()
            }
        })
        .collect();

    let ui_label_refs: Vec<&str> = ui_labels.iter().map(String::as_str).collect();
    let code_label_refs: Vec<&str> = code_labels.iter().map(String::as_str).collect();
    let ui_current = ui_values
        .iter()
        .position(|value| *value == app.prefs.font_family)
        .unwrap_or(0);
    let code_current = code_values
        .iter()
        .position(|value| *value == app.prefs.code_font_family)
        .unwrap_or(0);

    let ui_values_for_choose = ui_values.clone();
    let ui_labels_for_choose = ui_labels.clone();
    let ui_select = Select::new("font-ui", &ui_label_refs)
        .label(bi(lang, "界面字体", "UI font").to_string())
        .current(Some(ui_label_refs[ui_current]))
        .width(260.0)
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
            if let Some(index) = ui_labels_for_choose
                .iter()
                .position(|candidate| candidate == label)
            {
                app.prefs
                    .font_family
                    .clone_from(&ui_values_for_choose[index]);
                app.apply_fonts(tx);
            }
            app.settings_select = None;
        })
        .build(kit, layers);

    let code_values_for_choose = code_values.clone();
    let code_labels_for_choose = code_labels.clone();
    let code_select = Select::new("font-code", &code_label_refs)
        .label(bi(lang, "代码字体", "Code font").to_string())
        .current(Some(code_label_refs[code_current]))
        .width(260.0)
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
            if let Some(index) = code_labels_for_choose
                .iter()
                .position(|candidate| candidate == label)
            {
                app.prefs
                    .code_font_family
                    .clone_from(&code_values_for_choose[index]);
                app.apply_fonts(tx);
            }
            app.settings_select = None;
        })
        .build(kit, layers);

    let scale_values = ["small", "standard", "large", "xlarge", "xxlarge"];
    let scale_labels = [
        bi(lang, "小", "Small"),
        bi(lang, "标准", "Standard"),
        bi(lang, "大", "Large"),
        bi(lang, "特大", "X-large"),
        bi(lang, "超大", "XX-large"),
    ];
    let scale_current = scale_values
        .iter()
        .position(|value| *value == app.prefs.font_scale)
        .unwrap_or(1);
    let scale_picker = SegmentedControl::new(&scale_labels, Some(scale_current))
        .label(bi(lang, "字号档位", "Font scale").to_string())
        .fit()
        .on_pick(|app: &mut QraftApp, index, _tx| {
            if let Some(value) = ["small", "standard", "large", "xlarge", "xxlarge"].get(index) {
                app.set_font_scale(value);
            }
        })
        .build(kit);

    let weight_values = ["light", "regular", "medium", "semibold", "bold"];
    let weight_labels = [
        bi(lang, "细", "Light"),
        bi(lang, "常规", "Regular"),
        bi(lang, "中等", "Medium"),
        bi(lang, "半粗", "Semibold"),
        bi(lang, "粗体", "Bold"),
    ];
    let weight_current = weight_values
        .iter()
        .position(|value| *value == app.prefs.font_weight)
        .unwrap_or(1);
    let weight_picker = SegmentedControl::new(&weight_labels, Some(weight_current))
        .label(bi(lang, "字重档位", "Font weight").to_string())
        .fit()
        .on_pick(|app: &mut QraftApp, index, _tx| {
            if let Some(value) = ["light", "regular", "medium", "semibold", "bold"].get(index) {
                app.set_font_weight(value);
            }
        })
        .build(kit);

    let font_count = if system_fonts.is_empty() {
        String::new()
    } else {
        format!(
            "{} {}",
            system_fonts.len(),
            bi(lang, "个系统字体", "system fonts")
        )
    };

    col()
        .key("settings-font")
        .w_full()
        .gap(16.0)
        .child(section_heading(
            bi(lang, "字体", "Fonts"),
            bi(
                lang,
                "系统字体枚举 + 5 档字号（0.875×–1.375×）+ 5 档字重，即时生效",
                "System font enumeration + five size steps (0.875×–1.375×) + five weight steps, applied live",
            ),
            theme,
        ))
        .child(
            col()
                .w_full()
                .gap(8.0)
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
                .child(
                    col().key("font-scale-control").w_full().gap(6.0).child(font_control_row(
                        bi(lang, "字号", "Font size"),
                        scale_picker,
                        theme,
                    )),
                )
                .child(
                    col().key("font-weight-control").w_full().gap(6.0).child(font_control_row(
                        bi(lang, "字重", "Font weight"),
                        weight_picker,
                        theme,
                    )),
                )
                .child(if font_count.is_empty() {
                    rune::el()
                } else {
                    rune::text(font_count)
                        .font(ui::small())
                        .color(theme.muted_foreground)
                }),
        )
        .child(
            ui::card(theme, 14.0)
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "预览", "Preview"))
                        .font(ui::small_medium())
                        .color(theme.ink_3),
                )
                .child(
                    rune::text(bi(lang, "页标题 26 Medium", "Page title 26 Medium"))
                        .font(ui::hero())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(lang, "标题 15 Semibold", "Title 15 Semibold"))
                        .font(ui::title())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "正文 15 Regular · 行距 +5：编码、格式化、生成与图像处理都在本机完成。",
                        "Body 15 Regular · line height +5: encoding, formatting, generators and image work all run on this machine.",
                    ))
                    .font(ui::body())
                    .color(theme.ink_2)
                    .wrap(),
                )
                .child(
                    rune::text(bi(lang, "元信息 13 Medium", "Meta 13 Medium"))
                        .font(ui::label())
                        .color(theme.ink_3),
                )
                .child(
                    rune::text("QRAFT-05")
                        .font(ui::code())
                        .color(theme.ink_3),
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
                    .font(ui::label())
                    .color(theme.ink_2),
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
        .label(bi(lang, "界面语言", "Language").to_string())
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

    let history_input = TextInput::new(&app.history_max_input)
        .width(Some(120.0))
        .height(30.0)
        .label(bi(lang, "最大历史条数", "Max history entries").to_string())
        .placeholder("200".to_string())
        .invalid(app.history_max_invalid)
        .on_change(|app: &mut QraftApp, _tx: &mut rune::Tx| {
            let value = app.history_max_input.text.trim().to_string();
            match value.parse::<u32>() {
                Ok(max) if max <= 10_000 => {
                    app.history_max_invalid = false;
                    if app.prefs.history_max != max {
                        app.prefs.history_max = max;
                        app.prefs.save();
                    }
                }
                _ => app.history_max_invalid = true,
            }
        })
        .build(kit)
        .key("settings-history-max");

    let confirm_clear = Switch::new(app.prefs.confirm_clear_history)
        .label(bi(lang, "清空历史前确认", "Confirm before clearing").to_string())
        .hide_label()
        .on_toggle(|app: &mut QraftApp| {
            app.prefs.confirm_clear_history = !app.prefs.confirm_clear_history;
            app.prefs.save();
        })
        .build(kit);

    col()
        .key("settings-general")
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
                    bi(lang, "最大历史条数", "Max history entries"),
                    "历史页最多展示条数（0–10000）",
                    "Maximum entries shown on the history page (0–10000)",
                    lang,
                    theme,
                    history_input,
                ))
                .child(setting_row(
                    bi(lang, "清空历史前确认", "Confirm before clearing"),
                    "关闭后点击清空将立即删除 history.jsonl",
                    "When off, clearing history deletes history.jsonl immediately",
                    lang,
                    theme,
                    confirm_clear,
                ))
                .child(setting_row(
                    bi(lang, "历史记录", "History"),
                    "每次执行写入 history.jsonl，按上方上限展示",
                    "Each run appends to history.jsonl; shown up to the limit above",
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
                            if app.history_confirm || !app.prefs.confirm_clear_history {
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
    let favorite_count = app
        .prefs
        .favorites
        .iter()
        .filter(|id| catalog::by_id(id).is_some())
        .count();
    let recent_entries: Vec<_> = app
        .prefs
        .recents
        .iter()
        .filter_map(|id| catalog::by_id(id))
        .take(10)
        .collect();

    let mut favorites = col().w_full().gap(4.0);
    if favorite_count == 0 {
        favorites = favorites.child(
            col()
                .key("settings-favorites-empty")
                .w_full()
                .radius(8.0)
                .fill(theme.muted.alpha(0.35))
                .padding(10.0)
                .child(
                    rune::text(bi(
                        lang,
                        "还没有收藏。在工具页点击标题栏的星标，或从下方「所有工具」添加。",
                        "No favorites yet. Use the star in a tool header, or add one from All tools below.",
                    ))
                    .font(ui::small())
                    .color(theme.muted_foreground)
                    .wrap(),
                ),
        );
    }
    for tool_id in &app.prefs.favorites {
        let Some(entry) = catalog::by_id(tool_id) else {
            continue;
        };
        let name = catalog::name(entry, lang).to_string();
        favorites = favorites.child(
            row()
                .key(format!("settings-favorite-{}", entry.id))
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
                    rune::text(name.clone())
                        .font(ui::body())
                        .color(theme.foreground)
                        .grow(1.0)
                        .truncate()
                        .help_when_truncated(name),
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
                        .radius(6.0)
                        .hover(ui::hover_fill(theme))
                        .press(ui::press_fill(theme))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .help(bi(lang, "取消收藏", "Remove favorite"))
                        .on_press(move |app: &mut QraftApp| app.toggle_favorite(entry.id))
                        .child(glyph(&icons::X, 12.0, theme.muted_foreground)),
                ),
        );
    }

    let mut recents = col().w_full().gap(2.0);
    if recent_entries.is_empty() {
        recents = recents.child(
            rune::text(bi(
                lang,
                "暂无最近使用记录。打开任一工具后会显示在这里。",
                "No recent tools yet. Open a tool and it will appear here.",
            ))
            .font(ui::small())
            .color(theme.muted_foreground)
            .wrap(),
        );
    }
    let recent_count = recent_entries.len();
    for entry in recent_entries {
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
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                .cursor(rune::Cursor::Pointer)
                .on_press(move |app: &mut QraftApp| app.open_tool(entry.id))
                .child(glyph(catalog::icon(entry), 12.0, theme.muted_foreground))
                .child(
                    rune::text(label)
                        .font(ui::small())
                        .color(theme.foreground)
                        .truncate(),
                ),
        );
    }

    let mut all_tools = col().w_full().equal_columns(2).gap(4.0);
    for entry in catalog::tools() {
        let favorite = app.prefs.is_favorite(entry.id);
        let name = catalog::name(entry, lang).to_string();
        all_tools = all_tools.child(
            row()
                .key(format!("settings-tool-{}", entry.id))
                .w_full()
                .h(30.0)
                .min_w(0.0)
                .items_center()
                .gap(8.0)
                .px(8.0)
                .radius(6.0)
                .hover(theme.foreground.alpha(0.03))
                .child(glyph(catalog::icon(entry), 14.0, theme.muted_foreground))
                .child(
                    rune::text(name.clone())
                        .font(ui::small())
                        .color(theme.foreground)
                        .grow(1.0)
                        .truncate()
                        .help_when_truncated(name),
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
                        .radius(6.0)
                        .hover(ui::hover_fill(theme))
                        .press(ui::press_fill(theme))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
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

    col()
        .key("settings-tools")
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
                .key("settings-favorites")
                .w_full()
                .gap(8.0)
                .child(tool_group_heading(
                    bi(lang, "收藏", "Favorites"),
                    Some(favorite_count),
                    theme,
                ))
                .child(favorites),
        )
        .child(
            col()
                .key("settings-recents")
                .w_full()
                .gap(8.0)
                .child(tool_group_heading(
                    bi(lang, "最近使用", "Recent"),
                    Some(recent_count),
                    theme,
                ))
                .child(recents),
        )
        .child(
            col()
                .key("settings-import")
                .w_full()
                .gap(8.0)
                .child(tool_group_heading(
                    bi(lang, "数据备份与迁移", "Backup & migration"),
                    None,
                    theme,
                ))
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
                        .gap(6.0)
                        .px(8.0)
                        .radius(6.0)
                        .fill(if app.import_confirm {
                            theme.primary.alpha(0.14)
                        } else {
                            theme.muted
                        })
                        .border(1.0, theme.border)
                        .hover(if app.import_confirm {
                            theme.primary.alpha(0.2)
                        } else {
                            ui::hover_fill(theme)
                        })
                        .press(if app.import_confirm {
                            theme.primary.alpha(0.28)
                        } else {
                            ui::press_fill(theme)
                        })
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .cursor(rune::Cursor::Pointer)
                        .on_press(|app: &mut QraftApp| {
                            if app.import_confirm {
                                app.import_shell_prefs();
                            } else {
                                app.import_confirm = true;
                            }
                        })
                        .child(glyph(
                            &icons::Download,
                            12.0,
                            if app.import_confirm {
                                theme.primary
                            } else {
                                theme.muted_foreground
                            },
                        ))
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
                ))
                .child(setting_row(
                    bi(lang, "导入偏好 JSON", "Import preferences JSON"),
                    "读取本壳导出的偏好备份并立即应用主题/字体/快捷键（保留当前窗口位置）",
                    "Load a Qraft Rune preferences backup and apply theme/fonts/shortcuts immediately (window geometry is kept)",
                    lang,
                    theme,
                    row()
                        .key("settings-import-prefs-json")
                        .role("button")
                        .label(bi(lang, "导入偏好 JSON", "Import preferences JSON").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(26.0)
                        .items_center()
                        .gap(6.0)
                        .px(8.0)
                        .radius(6.0)
                        .fill(theme.muted)
                        .border(1.0, theme.border)
                        .hover(ui::hover_fill(theme))
                        .press(ui::press_fill(theme))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .cursor(rune::Cursor::Pointer)
                        .on_press(|app: &mut QraftApp, tx: &mut rune::Tx| {
                            let options = FileDialogOptions {
                                title: bi(app.lang, "导入偏好 JSON", "Import preferences JSON")
                                    .to_string(),
                                ..FileDialogOptions::default()
                            }
                            .filter("JSON", &["json"]);
                            tx.open_file(options, |app: &mut QraftApp, result, tx| {
                                if let Ok(Some(path)) = result {
                                    match std::fs::read_to_string(&path)
                                        .map_err(|error| error.to_string())
                                        .and_then(|text| app.import_prefs_json(&text))
                                    {
                                        Ok(()) => {
                                            app.apply_fonts(tx);
                                            app.notify(
                                                bi(app.lang, "已导入偏好", "Preferences imported")
                                                    .to_string(),
                                                path.display().to_string(),
                                            );
                                        }
                                        Err(error) => app.notify_error(
                                            bi(app.lang, "导入失败", "Import failed").to_string(),
                                            error,
                                        ),
                                    }
                                }
                            });
                        })
                        .child(glyph(&icons::Upload, 12.0, theme.muted_foreground))
                        .child(
                            rune::text(bi(lang, "导入偏好 JSON", "Import preferences JSON"))
                                .font(ui::small())
                                .color(theme.foreground),
                        ),
                ))
                .child(setting_row(
                    bi(lang, "导出偏好 JSON", "Export preferences JSON"),
                    "将收藏、最近、主题、字体、快捷键与工作区偏好导出为 JSON 备份文件",
                    "Export favorites, recents, theme, fonts, shortcuts and workspace preferences as a JSON backup",
                    lang,
                    theme,
                    row()
                        .key("settings-export-prefs")
                        .role("button")
                        .label(bi(lang, "导出偏好 JSON", "Export preferences JSON").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(26.0)
                        .items_center()
                        .gap(6.0)
                        .px(8.0)
                        .radius(6.0)
                        .fill(theme.muted)
                        .border(1.0, theme.border)
                        .hover(ui::hover_fill(theme))
                        .press(ui::press_fill(theme))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .cursor(rune::Cursor::Pointer)
                        .on_press(|app: &mut QraftApp, tx: &mut rune::Tx| {
                            let payload = match app.prefs.export_json() {
                                Ok(payload) => payload,
                                Err(error) => {
                                    app.notify_error(
                                        bi(app.lang, "导出失败", "Export failed").to_string(),
                                        error.to_string(),
                                    );
                                    return;
                                }
                            };
                            let options = FileDialogOptions {
                                title: bi(app.lang, "导出偏好 JSON", "Export preferences JSON")
                                    .to_string(),
                                file_name: Some("qraft-rune-prefs.json".to_string()),
                                ..FileDialogOptions::default()
                            }
                            .filter("JSON", &["json"]);
                            tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
                                if let Ok(Some(path)) = result {
                                    if let Err(error) = std::fs::write(&path, &payload) {
                                        app.notify_error(
                                            bi(app.lang, "导出失败", "Export failed").to_string(),
                                            error.to_string(),
                                        );
                                    } else {
                                        app.notify(
                                            bi(app.lang, "已导出偏好", "Preferences exported")
                                                .to_string(),
                                            path.display().to_string(),
                                        );
                                    }
                                }
                            });
                        })
                        .child(glyph(&icons::FileDown, 12.0, theme.muted_foreground))
                        .child(
                            rune::text(bi(lang, "导出偏好 JSON", "Export preferences JSON"))
                                .font(ui::small())
                                .color(theme.foreground),
                        ),
                )),
        )
        .child(
            col()
                .key("settings-editor")
                .w_full()
                .gap(8.0)
                .child(tool_group_heading(
                    bi(lang, "文本编辑器", "Text editor"),
                    None,
                    theme,
                ))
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
                    bi(lang, "缩略图", "Minimap"),
                    "右侧文档缩略图；超过 2 万行或 1.5 MB 自动隐藏",
                    "Right-side document minimap; hidden above 20k lines or 1.5 MB",
                    lang,
                    theme,
                    Switch::new(app.prefs.editor_minimap)
                        .label(bi(lang, "缩略图", "Minimap").to_string())
                        .hide_label()
                        .on_toggle(|app: &mut QraftApp| {
                            app.prefs.editor_minimap = !app.prefs.editor_minimap;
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
        .child(
            col()
                .key("settings-all-tools")
                .w_full()
                .gap(8.0)
                .child(tool_group_heading(
                    bi(lang, "所有工具", "All tools"),
                    Some(catalog::TOOL_COUNT),
                    theme,
                ))
                .child(
                    rune::text(bi(
                        lang,
                        "点击星标收藏；工具按分类顺序左右排列，随设置面板一起滚动。",
                        "Use the star to favorite; tools flow in two columns with the settings scroll.",
                    ))
                    .font(ui::small())
                    .color(theme.muted_foreground),
                )
                .child(all_tools),
        )
}

fn tool_group_heading(label: &str, count: Option<usize>, theme: &Theme) -> El {
    row()
        .items_center()
        .gap(6.0)
        .child(
            rune::text(label.to_string())
                .font(ui::label())
                .color(theme.foreground),
        )
        .child(count.map_or_else(rune::el, |count| {
            rune::el()
                .h(18.0)
                .px(5.0)
                .center()
                .radius(5.0)
                .fill(theme.surface_2)
                .child(
                    rune::text(count.to_string())
                        .font(ui::small_medium())
                        .color(theme.ink_3),
                )
        }))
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
                    .help(bi(lang, "恢复默认快捷键", "Reset shortcut"))
                    .focusable(true)
                    .press_on_return()
                    .h(24.0)
                    .px(8.0)
                    .center()
                    .radius(6.0)
                    .hover(ui::hover_fill(theme))
                    .press(ui::press_fill(theme))
                    .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                    .cursor(rune::Cursor::Pointer)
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
        .key("settings-shortcuts")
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
