//! 更新模态：展示版本、下载进度并启动官方安装包。

use rune::{Curve, Cx, Easing, El, Transition, col, row};
use rune_kit::{Kit, Progress, ScrollBar as _};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};
use crate::update::{UpdateDownload, UpdateStatus};

pub fn render(
    app: &QraftApp,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    cx: &Cx<QraftApp>,
) -> Option<El> {
    if !app.update_modal {
        return None;
    }
    let UpdateStatus::Available(info) = &app.update else {
        return None;
    };
    let (window_width, window_height) = cx.window_size();
    let width = (window_width - 32.0).clamp(320.0, 448.0);
    let max_height = (window_height - 32.0).max(0.0);
    let busy = app.update_modal_busy();

    let detail = info.notes.clone().unwrap_or_default();
    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .items_center()
                .gap(10.0)
                .child(ui::icon_box(
                    &icons::Download,
                    38.0,
                    18.0,
                    theme.primary.alpha(if theme.light { 0.1 } else { 0.16 }),
                    theme.primary,
                ))
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            rune::text(bi(lang, "安装更新", "Install update"))
                                .font(ui::body_medium())
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(format!(
                                "v{} → v{}",
                                env!("CARGO_PKG_VERSION"),
                                info.version
                            ))
                            .font(ui::small())
                            .color(theme.muted_foreground),
                        ),
                ),
        )
        .child(
            rune::text(bi(
                lang,
                "下载 GitHub Releases 的官方安装包并启动安装；安装期间当前窗口会关闭。",
                "Downloads the official GitHub Releases installer and launches it; this window closes during installation.",
            ))
            .font(ui::small())
            .color(theme.muted_foreground)
            .wrap(),
        );
    if !detail.is_empty() {
        body = body.child(
            col()
                .w_full()
                .max_h(140.0)
                .radius(6.0)
                .fill(theme.muted.alpha(0.45))
                .border(1.0, theme.border)
                .padding(10.0)
                .scroll(rune::ScrollSpec::default())
                .scroll_edge_fade(12.0)
                .child(
                    rune::text(detail)
                        .font(ui::small())
                        .color(theme.foreground)
                        .wrap(),
                )
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );
    }

    let mut actions = row().items_center().gap(8.0).justify_end();
    let url = info.url.clone();
    let signature = info.signature.clone();
    let version = info.version.clone();
    match &app.update_download {
        UpdateDownload::Idle => {
            body = body.child(
                rune::text(bi(
                    lang,
                    "更新包仅从 qraft 官方 Releases 下载，不读取其他地址；清单必须带签名。",
                    "The update package is downloaded only from Qraft's official Releases, and the manifest must be signed.",
                ))
                .font(ui::small())
                .color(theme.muted_foreground)
                .wrap(),
            );
            if signature.is_none() {
                body = body.child(
                    rune::text(bi(
                        lang,
                        "更新清单缺少签名，已拒绝下载。可打开 Releases 手动下载。",
                        "The update manifest has no signature, so the download is refused. Open Releases to download manually.",
                    ))
                    .font(ui::small())
                    .color(theme.destructive)
                    .wrap(),
                );
            }
            if let Some(url) = url.filter(|_| signature.is_some()) {
                actions = actions.child(modal_action(
                    "update-download",
                    bi(lang, "下载并安装", "Download and install"),
                    theme.primary,
                    theme.primary_foreground,
                    move |app: &mut QraftApp, _tx: &mut rune::Tx| {
                        crate::update::download(
                            app.handle.clone(),
                            url.clone(),
                            signature.clone(),
                            version.clone(),
                        );
                    },
                ));
            }
            actions = actions.child(releases_action(lang, theme));
        }
        UpdateDownload::Downloading(percent) => {
            body = body.child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .child(
                                rune::text(bi(lang, "正在下载…", "Downloading…"))
                                    .font(ui::small())
                                    .color(theme.foreground),
                            )
                            .child(
                                rune::text(format!("{percent}%"))
                                    .font(ui::small_medium().features("'tnum' 1"))
                                    .color(theme.muted_foreground),
                            ),
                    )
                    .child(Progress::new(Some(f32::from(*percent) / 100.0)).build(kit)),
            );
        }
        UpdateDownload::Ready(path) => {
            let path = path.clone();
            body = body.child(
                rune::text(bi(
                    lang,
                    "下载完成。点击「安装并重启」将运行官方安装包。",
                    "Download complete. Selecting Install and restart runs the official installer.",
                ))
                .font(ui::small())
                .color(theme.success)
                .wrap(),
            );
            actions = actions.child(modal_action(
                "update-install",
                bi(lang, "安装并重启", "Install and restart"),
                theme.primary,
                theme.primary_foreground,
                move |app: &mut QraftApp, _tx: &mut rune::Tx| {
                    crate::update::install(
                        app.handle.clone(),
                        &path,
                        signature.as_deref(),
                        &version,
                    );
                },
            ));
        }
        UpdateDownload::Installing => {
            body = body.child(
                rune::text(bi(lang, "正在启动安装程序…", "Starting the installer…"))
                    .font(ui::small())
                    .color(theme.muted_foreground),
            );
        }
        UpdateDownload::Failed(error) => {
            body = body.child(
                rune::text(format!(
                    "{}: {error}",
                    bi(lang, "更新失败", "Update failed")
                ))
                .font(ui::small())
                .color(theme.destructive)
                .wrap(),
            );
            if let Some(url) = url.filter(|_| signature.is_some()) {
                actions = actions.child(modal_action(
                    "update-retry",
                    bi(lang, "重试", "Retry"),
                    theme.primary,
                    theme.primary_foreground,
                    move |app: &mut QraftApp, _tx: &mut rune::Tx| {
                        crate::update::download(
                            app.handle.clone(),
                            url.clone(),
                            signature.clone(),
                            version.clone(),
                        );
                    },
                ));
            }
            actions = actions.child(releases_action(lang, theme));
        }
    }
    if busy {
        actions = actions.child(
            rune::text(bi(
                lang,
                "正在下载或安装更新，完成后可关闭窗口",
                "Update in progress; closing is disabled until it finishes",
            ))
            .font(ui::small())
            .color(theme.muted_foreground),
        );
    } else {
        actions = actions.child(modal_action(
            "update-cancel",
            bi(lang, "取消", "Cancel"),
            theme.muted,
            theme.foreground,
            |app: &mut QraftApp, _tx: &mut rune::Tx| {
                app.close_update_modal();
            },
        ));
    }
    body = body.child(actions);

    let mut close_button = rune::el()
        .key("update-close")
        .role("button")
        .label(if busy {
            bi(
                lang,
                "更新进行中，暂不可关闭",
                "Update in progress, cannot close",
            )
        } else {
            bi(lang, "关闭", "Close")
        })
        .focusable(true)
        .autofocus()
        .press_on_return()
        .aria_disabled(busy)
        .size(24.0, 24.0)
        .center()
        .radius(6.0)
        .hover(theme.foreground.alpha(0.08))
        .press(theme.foreground.alpha(0.14))
        .help(bi(lang, "关闭", "Close"))
        .child(glyph(&icons::X, 13.0, theme.muted_foreground));
    if busy {
        close_button = close_button.opacity(0.4).cursor(rune::Cursor::Default);
    } else {
        close_button = close_button.on_press(|app: &mut QraftApp| {
            app.close_update_modal();
        });
    }

    let scrim = rune::el()
        .key("update-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
        )
        .on_press(|app: &mut QraftApp| {
            app.close_update_modal();
        });
    let surface = col()
        .key("update-modal")
        .w(width)
        .max_h(max_height)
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
        .child(
            row()
                .w_full()
                .h(44.0)
                .items_center()
                .justify_between()
                .px(16.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(bi(lang, "应用更新", "App update"))
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(close_button),
        )
        .child(col().w_full().padding(16.0).gap(12.0).child(body));
    Some(
        col()
            .key("update-overlay")
            .role("dialog")
            .label(bi(lang, "应用更新", "App update").to_string())
            .modal(false, |app: &mut QraftApp| {
                app.close_update_modal();
            })
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .child(scrim)
            .child(surface),
    )
}

/// 模态动作按钮：可聚焦、Enter/Space 可激活，焦点环跟随主题。
fn modal_action(
    key: &'static str,
    label: &'static str,
    fill: rune::Color,
    ink: rune::Color,
    action: impl Fn(&mut QraftApp, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .hover(fill.alpha(0.88))
        .press(fill.alpha(0.78))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(ink),
        )
        .on_press(action)
}

/// 更新失败/缺签名时的官方 Releases 回退入口（Tauri/GPUI 同口径）。
fn releases_action(lang: Lang, theme: &Theme) -> El {
    row()
        .key("update-releases")
        .role("button")
        .label(bi(lang, "打开 Releases", "Open Releases").to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.muted)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .child(
            rune::text(bi(lang, "打开 Releases", "Open Releases"))
                .font(ui::small_medium())
                .color(theme.foreground),
        )
        .on_press(|_app: &mut QraftApp, tx: &mut rune::Tx| {
            let _ = tx.open_url(crate::update::RELEASES_URL);
        })
}
