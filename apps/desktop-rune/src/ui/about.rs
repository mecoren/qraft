//! 关于浮层：版本信息 / 更新日志 / 许可 / 开源组件。

use rune::{Curve, Cx, Easing, El, ScrollSpec, TextStyle, Transition, col, row};
use rune_kit::{Kit, ScrollBar as _};

use crate::app::{AboutTab, QraftApp};
use crate::catalog::icons;
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, glyph};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, cx: &Cx<QraftApp>) -> El {
    let lang = app.lang;
    let (window_width, window_height) = cx.window_size();
    let max_width = (window_width - 32.0).max(0.0);
    let max_height = (window_height - 32.0).max(0.0);
    let width = max_width.min(920.0).max(560.0_f32.min(max_width));
    let height = max_height.min(640.0).max(420.0_f32.min(max_height));

    let scrim = rune::el()
        .key("about-scrim")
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

    let tabs = [
        (AboutTab::Info, "信息", "Info", &icons::Info),
        (AboutTab::Changelog, "更新日志", "Changelog", &icons::Clock),
        (AboutTab::Licenses, "许可", "License", &icons::BookOpen),
        (AboutTab::Components, "开源组件", "Components", &icons::Code),
    ];
    let mut nav = col()
        .w(176.0)
        .h_full()
        .shrink()
        .gap(2.0)
        .padding(8.0)
        .fill(theme.muted.alpha(0.3))
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border);
    for (tab, zh, en, icon) in tabs {
        let active = app.about_tab == tab;
        let mut item = row()
            .h(36.0)
            .w_full()
            .items_center()
            .gap(8.0)
            .px(12.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .child(glyph(
                icon,
                16.0,
                if active {
                    theme.accent_foreground
                } else {
                    theme.muted_foreground
                },
            ))
            .child(
                rune::text(bi(lang, zh, en))
                    .font(TextStyle::new(14.0, if active { 500.0 } else { 400.0 }))
                    .color(if active {
                        theme.accent_foreground
                    } else {
                        theme.muted_foreground
                    }),
            );
        if active {
            item = item.fill(theme.accent);
        } else {
            item = ui::interactive_row(item, theme, 6.0);
        }
        item = item
            .key(format!("about-tab-{zh}"))
            .role("tab")
            .label(bi(lang, zh, en).to_string())
            .focusable(true)
            .on_press(move |app: &mut QraftApp| app.about_tab = tab);
        nav = nav.child(item);
    }

    let content = match app.about_tab {
        AboutTab::Info => info(app, theme, lang),
        AboutTab::Changelog => changelog(app, theme, lang),
        AboutTab::Licenses => licenses(app, theme, lang),
        AboutTab::Components => components(app, theme, lang),
    };

    let header = row()
        .w_full()
        .h(48.0)
        .shrink()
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
                    rune::text(bi(lang, "关于", "About"))
                        .font(TextStyle::new(13.0, 600.0))
                        .color(theme.foreground),
                ),
        )
        .child(
            rune::el()
                .key("about-close")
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
        .key("about")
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
        .child(
            row().w_full().grow(1.0).min_h(0.0).child(nav).child(
                col()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(
                        col()
                            .w_full()
                            .items_center()
                            .padding(24.0)
                            .child(col().w_full().max_w(768.0).child(content)),
                    )
                    .scroll_bar(kit),
            ),
        );

    col()
        .key("about-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(surface)
}

fn info(app: &QraftApp, theme: &Theme, lang: crate::i18n::Lang) -> El {
    col()
        .w_full()
        .gap(16.0)
        .child(
            row()
                .items_center()
                .gap(14.0)
                .child(ui::icon_box(
                    &icons::CodeXml,
                    56.0,
                    28.0,
                    theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
                    theme.primary,
                ))
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            row()
                                .items_center()
                                .gap(8.0)
                                .child(
                                    rune::text("Qraft")
                                        .font(TextStyle::new(22.0, 700.0))
                                        .color(theme.foreground),
                                )
                                .child(
                                    rune::text(format!("v{}", env!("CARGO_PKG_VERSION")))
                                        .font(ui::SMALL)
                                        .color(theme.muted_foreground),
                                ),
                        )
                        .child(
                            rune::text(bi(
                                lang,
                                "本地优先的跨平台开发者工具箱",
                                "A local-first, cross-platform developer toolbox",
                            ))
                            .font(ui::BODY)
                            .color(theme.muted_foreground),
                        ),
                ),
        )
        .child(
            rune::text(bi(
                lang,
                "Rust 工具引擎 + rune GPU 界面。无遥测、无账号，全部处理在本机完成。",
                "Rust tool engine with Rune's GPU UI. No telemetry, no account; everything runs locally.",
            ))
            .font(ui::BODY)
            .color(theme.foreground)
            .wrap(),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(kv(
                    bi(lang, "应用版本", "Version"),
                    env!("CARGO_PKG_VERSION"),
                    theme,
                    lang,
                ))
                .child(kv(bi(lang, "UI 框架", "UI framework"), "Rune 0.0.1 (rune-kit)", theme, lang))
                .child(kv(
                    bi(lang, "工具引擎", "Tool engine"),
                    "qraft-core 0.3.8",
                    theme,
                    lang,
                ))
                .child(kv(
                    bi(lang, "数据目录", "Data directory"),
                    crate::prefs::data_dir().display().to_string(),
                    theme,
                    lang,
                )),
        )
        .child(update_block(app, theme, lang))
        .child(
            rune::text(bi(
                lang,
                "MIT License · © Qraft Team",
                "MIT License · © Qraft Team",
            ))
            .font(ui::SMALL)
            .color(theme.muted_foreground),
        )
        .child(
            rune::text(bi(
                lang,
                "GitHub: github.com/mecoren/qraft",
                "GitHub: github.com/mecoren/qraft",
            ))
            .font(ui::SMALL)
            .color(theme.primary),
        )
        .child(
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
        )
}

fn kv(label: &str, value: impl Into<String>, theme: &Theme, _lang: crate::i18n::Lang) -> El {
    row()
        .w_full()
        .items_center()
        .gap(12.0)
        .child(
            row().w(140.0).shrink().child(
                rune::text(label.to_string())
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
            ),
        )
        .child(
            rune::text(value.into())
                .font(ui::SMALL)
                .color(theme.foreground)
                .truncate(),
        )
}

fn changelog(app: &QraftApp, theme: &Theme, lang: crate::i18n::Lang) -> El {
    type Change = (&'static str, &'static str);
    type Entry = (&'static str, &'static str, &'static [Change]);
    let entries: [Entry; 3] = [
        (
            "0.3.8",
            "2026-12-09",
            &[
                (
                    "新增 rune 桌面壳（apps/desktop-rune）",
                    "New Rune desktop shell (apps/desktop-rune)",
                ),
                (
                    "43 工具目录与 qraft-core 执行链路",
                    "43-tool catalog and qraft-core execution",
                ),
                ("7 套主题与双语界面", "Seven palettes and bilingual UI"),
            ],
        ),
        (
            "0.3.7",
            "2026-12-08",
            &[
                (
                    "GPUI 壳：设置/关于 1:1 对齐",
                    "GPUI shell: settings/about parity",
                ),
                (
                    "工具卡悬停光晕与搜索命中高亮",
                    "Tool card hover glow and search highlights",
                ),
                (
                    "默认值契约对齐 Tauri",
                    "Default-value contract aligned with Tauri",
                ),
            ],
        ),
        (
            "0.3.6",
            "2026-12-07",
            &[
                (
                    "文本比较多 Tab 与块拷贝",
                    "Multi-tab text compare and block copy",
                ),
                (
                    "文件夹分析流式进度/取消",
                    "Streaming folder analysis with cancel",
                ),
                (
                    "JSON 历史与 JSONPath/JMESPath",
                    "JSON history and JSONPath/JMESPath",
                ),
            ],
        ),
    ];
    let mut list = col().w_full().gap(16.0);
    for (version, date, changes) in entries {
        let mut items = col().w_full().gap(4.0);
        for (zh, en) in changes {
            items = items.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(glyph(&icons::Check, 12.0, theme.success))
                    .child(
                        rune::text(bi(lang, zh, en))
                            .font(ui::SMALL)
                            .color(theme.foreground)
                            .wrap(),
                    ),
            );
        }
        list = list.child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .items_center()
                        .gap(8.0)
                        .child(
                            rune::text(format!("v{version}"))
                                .font(ui::TITLE)
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(date)
                                .font(ui::SMALL)
                                .color(theme.muted_foreground),
                        ),
                )
                .child(items),
        );
    }
    col()
        .w_full()
        .gap(12.0)
        .child(
            rune::text(bi(app.lang, "更新日志", "Changelog"))
                .font(ui::H2)
                .color(theme.foreground),
        )
        .child(list)
}

fn licenses(app: &QraftApp, theme: &Theme, lang: crate::i18n::Lang) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(
            rune::text(bi(lang, "MIT License", "MIT License"))
                .font(ui::H2)
                .color(theme.foreground),
        )
        .child(
            rune::text(
                "Copyright © Qraft Team\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.",
            )
            .font(TextStyle::new(11.5, 400.0).mono())
            .color(theme.muted_foreground)
            .wrap(),
        )
        .child(
            rune::text(bi(
                app.lang,
                "第三方组件许可见 THIRD-PARTY-NOTICES。",
                "Third-party licenses are listed in THIRD-PARTY-NOTICES.",
            ))
            .font(ui::SMALL)
            .color(theme.muted_foreground),
        )
}

fn components(app: &QraftApp, theme: &Theme, lang: crate::i18n::Lang) -> El {
    let items = [
        ("Rune", "GPU UI framework (renderer, text, layout, springs)"),
        ("rune-kit", "Buttons, inputs, overlays, shell components"),
        ("qraft-core", "Pure Rust tool engine and backend tools"),
        ("tokio", "Async runtime for backend tool execution"),
        ("serde / serde_json", "Configuration and data contracts"),
        (
            "base64 / sha2 / hmac / aes-gcm",
            "Codec and crypto primitives",
        ),
        ("chrono / chrono-tz", "Timestamp and time zone conversion"),
        ("quick-xml / serde_yaml / toml / sqlformat", "Formatters"),
        ("image / png / oxipng / gif / qrcode", "Graphics and QR"),
        ("similar", "Text diff"),
    ];
    let mut list = col().w_full().gap(4.0);
    for (name, description) in items {
        list = list.child(
            row()
                .w_full()
                .min_h(32.0)
                .items_center()
                .gap(10.0)
                .px(8.0)
                .radius(6.0)
                .fill(theme.card)
                .border(1.0, theme.border)
                .child(glyph(&icons::Box, 14.0, theme.muted_foreground))
                .child(
                    rune::text(name.to_string())
                        .font(ui::BODY_MEDIUM)
                        .color(theme.foreground)
                        .w(220.0),
                )
                .child(
                    rune::text(description.to_string())
                        .font(ui::SMALL)
                        .color(theme.muted_foreground)
                        .truncate(),
                ),
        );
    }
    col()
        .w_full()
        .gap(12.0)
        .child(
            rune::text(bi(lang, "开源组件", "Open-source components"))
                .font(ui::H2)
                .color(theme.foreground),
        )
        .child(
            rune::text(bi(
                app.lang,
                "全部依赖均为宽松许可，完整清单见 THIRD-PARTY-NOTICES。",
                "All dependencies use permissive licenses; see THIRD-PARTY-NOTICES.",
            ))
            .font(ui::SMALL)
            .color(theme.muted_foreground),
        )
        .child(list)
}

/// 关于页「更新」卡片：手动检查 GitHub Releases（只读版本号，不自动安装）。
fn update_block(app: &QraftApp, theme: &Theme, lang: crate::i18n::Lang) -> El {
    use crate::update::UpdateStatus;

    let (label, detail, tone) = match &app.update {
        UpdateStatus::Idle => (
            bi(lang, "尚未检查更新", "Not checked yet").to_string(),
            bi(
                lang,
                "只读取 GitHub Releases 的版本号",
                "Only reads the version from GitHub Releases",
            )
            .to_string(),
            theme.muted_foreground,
        ),
        UpdateStatus::Checking => (
            bi(lang, "正在检查…", "Checking…").to_string(),
            String::new(),
            theme.muted_foreground,
        ),
        UpdateStatus::Latest => (
            format!(
                "{} v{}",
                bi(lang, "已是最新版本", "Up to date"),
                env!("CARGO_PKG_VERSION")
            ),
            String::new(),
            theme.success,
        ),
        UpdateStatus::Available(info) => (
            format!(
                "{} v{}",
                bi(lang, "发现新版本", "New version"),
                info.version
            ),
            info.notes.clone().unwrap_or_default(),
            theme.warning,
        ),
        UpdateStatus::Failed(error) => (
            bi(lang, "检查失败", "Check failed").to_string(),
            error.clone(),
            theme.destructive,
        ),
    };
    let checking = app.update.checking();
    let mut check_button = row()
        .h(26.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if checking { theme.muted } else { theme.primary })
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(if checking {
                bi(lang, "检查中…", "Checking…")
            } else {
                bi(lang, "检查更新", "Check for updates")
            })
            .font(ui::SMALL_MEDIUM)
            .color(if checking {
                theme.muted_foreground
            } else {
                theme.primary_foreground
            }),
        );
    if !checking {
        check_button = check_button.on_press(|app: &mut QraftApp| {
            app.update = UpdateStatus::Checking;
            crate::update::check(app.handle.clone());
        });
    }

    let mut card = ui::card(theme, 10.0)
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    rune::text(bi(lang, "应用更新", "App updates"))
                        .font(ui::BODY_MEDIUM)
                        .color(theme.foreground),
                )
                .child(check_button),
        )
        .child(rune::text(label).font(ui::SMALL).color(tone).wrap());
    if !detail.is_empty() {
        card = card.child(
            rune::text(detail)
                .font(ui::SMALL)
                .color(theme.muted_foreground)
                .wrap(),
        );
    }
    if let UpdateStatus::Available(info) = &app.update
        && let Some(url) = info.url.clone()
    {
        card = card.child(
            row()
                .h(26.0)
                .px(10.0)
                .center()
                .radius(6.0)
                .fill(theme.muted)
                .cursor(rune::Cursor::Pointer)
                .child(
                    rune::text(bi(lang, "前往下载", "Open download"))
                        .font(ui::SMALL_MEDIUM)
                        .color(theme.foreground),
                )
                .on_press_tx(move |_app: &mut QraftApp, tx: &mut rune::Tx| {
                    let _ = tx.open_url(&url);
                }),
        );
    }
    card
}
