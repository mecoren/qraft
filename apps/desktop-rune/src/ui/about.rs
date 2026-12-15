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
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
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
            .press_on_return()
            .on_press(move |app: &mut QraftApp| app.about_tab = tab);
        nav = nav.child(item);
    }

    let content = match app.about_tab {
        AboutTab::Info => info(app, theme, lang),
        AboutTab::Changelog => super::about_data::changelog(app, theme, lang),
        AboutTab::Licenses => super::about_data::licenses(app, theme, lang),
        AboutTab::Components => super::about_data::components(app, theme, kit, lang),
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
        .key("about")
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
                    .scroll_bar_styled(ui::scroll_style(kit, theme)),
            ),
        );

    col()
        .key("about-overlay")
        .role("dialog")
        .label(bi(lang, "关于", "About").to_string())
        .modal(false, |app: &mut QraftApp| app.close_overlay())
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
                                        .font(ui::small())
                                        .color(theme.muted_foreground),
                                ),
                        )
                        .child(
                            rune::text(bi(
                                lang,
                                "本地优先的跨平台开发者工具箱",
                                "A local-first, cross-platform developer toolbox",
                            ))
                            .font(ui::body())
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
            .font(ui::body())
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
        .child(file_assoc_block(theme, lang))
        .child(
            rune::text(bi(
                lang,
                "MIT License · © Qraft Team",
                "MIT License · © Qraft Team",
            ))
            .font(ui::small())
            .color(theme.muted_foreground),
        )
        .child(
            rune::text(bi(
                lang,
                "GitHub: github.com/mecoren/qraft",
                "GitHub: github.com/mecoren/qraft",
            ))
            .font(ui::small())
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
            .font(ui::small())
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
                    .font(ui::small())
                    .color(theme.muted_foreground),
            ),
        )
        .child(
            rune::text(value.into())
                .font(ui::small())
                .color(theme.foreground)
                .truncate(),
        )
}

/// 关于页「文件关联」卡片：注册/移除当前用户 `HKCU` 的 `OpenWithProgids`。
fn file_assoc_block(theme: &Theme, lang: crate::i18n::Lang) -> El {
    let registered = crate::file_assoc::is_registered();
    let label = if registered {
        bi(lang, "移除文件关联", "Remove file associations")
    } else {
        bi(lang, "注册文件关联", "Register file associations")
    };
    ui::card(theme, 10.0)
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    rune::text(bi(lang, "文件关联", "File associations"))
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(
                    row()
                        .key("about-file-assoc")
                        .role("button")
                        .label(label.to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(26.0)
                        .px(10.0)
                        .center()
                        .radius(6.0)
                        .fill(if registered {
                            theme.muted
                        } else {
                            theme.primary
                        })
                        .hover(if registered {
                            theme.muted.alpha(0.8)
                        } else {
                            theme.primary.alpha(0.88)
                        })
                        .press(if registered {
                            theme.muted.alpha(0.65)
                        } else {
                            theme.primary.alpha(0.78)
                        })
                        .cursor(rune::Cursor::Pointer)
                        .child(
                            rune::text(label)
                                .font(ui::small_medium())
                                .color(if registered {
                                    theme.foreground
                                } else {
                                    theme.primary_foreground
                                }),
                        )
                        .on_press(|app: &mut QraftApp| {
                            let result = if crate::file_assoc::is_registered() {
                                crate::file_assoc::unregister()
                            } else {
                                std::env::current_exe()
                                    .map_err(|error| error.to_string())
                                    .and_then(|exe| crate::file_assoc::register(&exe))
                            };
                            match result {
                                Ok(()) => app.notify(
                                    bi(app.lang, "文件关联已更新", "File associations updated")
                                        .to_string(),
                                    bi(
                                        app.lang,
                                        "可在「打开方式」中选择 Qraft Rune",
                                        "Choose Qraft Rune from Open with",
                                    )
                                    .to_string(),
                                ),
                                Err(error) => app.notify_error(
                                    bi(app.lang, "文件关联更新失败", "File associations failed")
                                        .to_string(),
                                    error,
                                ),
                            }
                        }),
                ),
        )
        .child(
            rune::text(bi(
                lang,
                "只写入当前用户 HKCU\\Software\\Classes 的 OpenWithProgids，不抢占默认打开方式，可随时撤销。",
                "Writes only to the current user's HKCU\\Software\\Classes OpenWithProgids; it never takes over the default and can be undone.",
            ))
            .font(ui::small())
            .color(theme.muted_foreground)
            .wrap(),
        )
}

fn update_block(app: &QraftApp, theme: &Theme, lang: crate::i18n::Lang) -> El {
    use crate::update::UpdateStatus;

    let (label, detail, tone) = match &app.update {
        UpdateStatus::Idle => (
            bi(lang, "尚未检查更新", "Not checked yet").to_string(),
            bi(
                lang,
                "可下载更新包并在安装前做 minisign 验签",
                "Downloads are verified with minisign before install",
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
    let check_label = if checking {
        bi(lang, "检查中…", "Checking…")
    } else {
        bi(lang, "检查更新", "Check for updates")
    };
    let mut check_button = row()
        .key("about-check-update")
        .role("button")
        .label(check_label.to_string())
        .focusable(true)
        .press_on_return()
        .h(26.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if checking { theme.muted } else { theme.primary })
        .hover(if checking {
            theme.muted.alpha(0.8)
        } else {
            theme.primary.alpha(0.88)
        })
        .press(theme.primary.alpha(0.78))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(check_label)
                .font(ui::small_medium())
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
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(check_button),
        )
        .child(rune::text(label).font(ui::small()).color(tone).wrap());
    if !detail.is_empty() {
        card = card.child(
            rune::text(detail)
                .font(ui::small())
                .color(theme.muted_foreground)
                .wrap(),
        );
    }
    if let UpdateStatus::Available(info) = &app.update
        && let Some(url) = info.url.clone()
    {
        card = card.child(
            row()
                .items_center()
                .gap(8.0)
                .child(
                    row()
                        .key("about-update-install")
                        .role("button")
                        .label(bi(lang, "下载并安装", "Download and install").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(26.0)
                        .px(10.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.primary)
                        .hover(theme.primary.alpha(0.88))
                        .press(theme.primary.alpha(0.78))
                        .cursor(rune::Cursor::Pointer)
                        .child(
                            rune::text(bi(lang, "下载并安装", "Download and install"))
                                .font(ui::small_medium())
                                .color(theme.primary_foreground),
                        )
                        .on_press(|app: &mut QraftApp, tx: &mut rune::Tx| {
                            app.update_modal = true;
                            app.update_download = crate::update::UpdateDownload::Idle;
                            tx.focus_when_shown("update-close", true);
                        }),
                )
                .child(
                    row()
                        .key("about-update-open")
                        .role("button")
                        .label(bi(lang, "前往下载", "Open download").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(26.0)
                        .px(10.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.muted)
                        .hover(theme.muted.alpha(0.8))
                        .press(theme.muted.alpha(0.65))
                        .cursor(rune::Cursor::Pointer)
                        .child(
                            rune::text(bi(lang, "前往下载", "Open download"))
                                .font(ui::small_medium())
                                .color(theme.foreground),
                        )
                        .on_press(move |_app: &mut QraftApp, tx: &mut rune::Tx| {
                            let _ = tx.open_url(&url);
                        }),
                ),
        );
    }
    card
}
