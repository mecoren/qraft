//! 关于面板：应用信息 / 更新日志 / 开源许可 / 开源组件。
//!
//! 结构与 Tauri `AboutDialog.tsx` 对齐：920×640 模态、左侧四分区菜单、
//! 右侧滚动内容。更新日志、许可与组件数据来自 `scripts/gen-gpui-about.mjs`
//! 生成物（与前端 `changelog.ts` / `AboutDialog.tsx` 同源）。

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{ActiveTheme, Disableable as _, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::about::{self, Component, License, Version};
use crate::i18n::{self, Lang};
use crate::ui::interaction;
use crate::ui::shell::{AboutSection, Overlay, OverlayCorner, QraftShell};

/// 默认尺寸与最小尺寸（与 Tauri `AboutDialog.tsx` 一致）。
pub const DEFAULT_SIZE: (f32, f32) = (920., 640.);
pub const MIN_SIZE: (f32, f32) = (560., 420.);
const MENU_WIDTH: f32 = 176.;
const RELEASES_URL: &str = "https://github.com/mecoren/qraft/releases";

/// 人类可读字节数（更新包大小；与 Tauri `formatBytes` 同口径）。
fn human_bytes(bytes: u64) -> String {
    crate::logic::units::human_bytes(bytes)
}

/// 更新检查结果行：状态文字 + 需要时给出手动下载入口。
fn update_status_line(shell: &QraftShell, lang: Lang, cx: &Context<QraftShell>) -> AnyElement {
    use crate::ui::shell::UpdateStatus;

    let theme = cx.theme();
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(gpui::rems(11.0 / 15.0));
    match shell.update_status() {
        None if shell.update_checking() => {
            row = row
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "settings.checking"));
        }
        None => {}
        Some(UpdateStatus::Latest) => {
            row = row.text_color(theme.success).child(i18n::t_with(
                lang,
                "settings.up_to_date_toast",
                &[("version", env!("CARGO_PKG_VERSION"))],
            ));
        }
        Some(UpdateStatus::Available(info)) => {
            row = row.text_color(theme.primary).child(i18n::t_with(
                lang,
                "settings.new_version_found",
                &[("version", &info.version)],
            ));
            let mut detail = Vec::new();
            if let Some(published) = info.published.as_ref() {
                detail.push(published.clone());
            }
            if let Some(size) = info.size {
                detail.push(human_bytes(size));
            }
            if !detail.is_empty() {
                row = row.child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(detail.join(" · ")),
                );
            }
        }
        Some(UpdateStatus::Failed) => {
            row = row
                .text_color(theme.danger)
                .child(i18n::t(lang, "settings.update_unreachable"));
        }
    }

    if matches!(shell.update_status(), Some(UpdateStatus::Failed)) {
        row = row.child(
            Button::new("about-open-releases")
                .small()
                .ghost()
                .label("GitHub Releases")
                .on_click(|_, _, _| {
                    crate::boot::link::open_external(RELEASES_URL);
                }),
        );
    }
    row.into_any_element()
}

/// 发现新版本时的更新弹窗（Tauri `UpdateSection.tsx` 同构）。
///
/// latest.json 同时提供安装包 URL 与 minisign 签名：签名存在时显示「立即更新」，
/// 下载后用 Tauri 公钥验签再静默安装；缺少签名时退回「前往 GitHub 下载整包」。
/// 弹窗由 `overlays` 铺在关于面板之上，下载期间禁用全部关闭途径。
#[allow(clippy::too_many_lines)]
pub fn update_dialog(
    shell: &QraftShell,
    lang: Lang,
    cx: &Context<QraftShell>,
) -> Option<AnyElement> {
    use crate::ui::shell::UpdateStatus;

    let UpdateStatus::Available(info) = shell.update_status()? else {
        return None;
    };
    let theme = cx.theme();
    let notes = info.notes.clone().unwrap_or_default();
    let url = info.url.clone();
    let installing = shell.update_installing();
    let progress = shell.update_progress();
    // 只有带签名且是 Windows NSIS 包才走静默安装；其余包型回退到下载页。
    let can_auto_install = info.signature.is_some()
        && crate::boot::updater::supports_auto_install(info.url.as_deref().unwrap_or_default());
    let install_error = shell.update_install_error().map(str::to_string);

    let mut card = div()
        .id("about-update-dialog")
        .test_support()
        .w(px(448.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .p(px(20.))
        .shadow(crate::theme::palette_shadow())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .text_size(gpui::rems(1.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(i18n::t_with(
                    lang,
                    "settings.new_version_found",
                    &[("version", &info.version)],
                )),
        )
        .child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t_with(
                    lang,
                    "settings.current_version",
                    &[("version", env!("CARGO_PKG_VERSION"))],
                )),
        )
        .child({
            let install_mode_key = if can_auto_install {
                "settings.install_mode_auto"
            } else {
                "settings.install_mode_manual"
            };
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "settings.install_mode_label"))
                .child(
                    div()
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, install_mode_key)),
                )
        });
    if !notes.is_empty() {
        card = card.child(
            div()
                .id("about-update-notes")
                .max_h(px(160.))
                .overflow_y_scroll()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .p(px(8.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(notes),
        );
    }
    if installing {
        if let Some(percent) = progress {
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .h(px(6.))
                            .w_full()
                            .overflow_hidden()
                            .rounded_full()
                            .bg(theme.muted)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(theme.primary)
                                    .w(gpui::relative(f32::from(percent) / 100.0)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.primary)
                            .child(i18n::t_with(
                                lang,
                                "settings.downloading",
                                &[("progress", &format!(" {percent}%"))],
                            )),
                    ),
            );
        } else {
            // 服务器未提供长度：不确定态只给文案（与 Tauri 不渲染 Progress 一致）。
            card = card.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.primary)
                    .child(i18n::t_with(
                        lang,
                        "settings.downloading",
                        &[("progress", "…")],
                    )),
            );
        }
    }
    if let Some(error) = install_error {
        card = card.child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.danger)
                .child(i18n::t_with(
                    lang,
                    "settings.install_failed_toast",
                    &[("message", &error)],
                )),
        );
    }
    card = card.child(
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("about-update-later")
                    .small()
                    .ghost()
                    .disabled(installing)
                    .label(i18n::t(lang, "settings.later"))
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_update(cx))),
            )
            .child(
                Button::new("about-update-open-releases")
                    .small()
                    .outline()
                    .disabled(installing)
                    .label(i18n::t(lang, "settings.open_releases"))
                    .on_click(|_, _, _| {
                        crate::boot::link::open_external(RELEASES_URL);
                    }),
            )
            .when(can_auto_install, |this| {
                this.child(
                    Button::new("about-update-install")
                        .small()
                        .primary()
                        .disabled(installing)
                        .label(if installing {
                            i18n::t_with(lang, "settings.downloading", &[("progress", "")])
                        } else {
                            i18n::t(lang, "settings.install_now").to_string()
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.install_update(window, cx);
                        })),
                )
            })
            .when(!can_auto_install, |this| {
                this.child(
                    Button::new("about-update-download")
                        .small()
                        .primary()
                        .disabled(installing)
                        .label(i18n::t(lang, "settings.go_download"))
                        .on_click(move |_, _, _| {
                            crate::boot::link::open_external(
                                url.as_deref().unwrap_or(RELEASES_URL),
                            );
                        }),
                )
            }),
    );
    Some(card.into_any_element())
}

/// 渲染关于面板（遮罩由 `overlays` 负责）。
#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();

    let menu = AboutSection::ALL
        .iter()
        .map(|section| {
            let (key, icon) = match section {
                AboutSection::Info => ("chrome.about.nav_info", "info"),
                AboutSection::Changelog => ("chrome.about.nav_changelog", "clock-arrow-down"),
                AboutSection::Licenses => ("chrome.about.nav_licenses", "book-open"),
                AboutSection::Components => ("chrome.about.nav_components", "code"),
                AboutSection::Capabilities => ("chrome.about.nav_capabilities", "list-checks"),
            };
            menu_item(
                shell,
                *section,
                i18n::t(lang, key),
                icon,
                shell.about_section() == *section,
                window,
                cx,
            )
        })
        .collect::<Vec<_>>();

    let content = match shell.about_section() {
        AboutSection::Info => info_section(shell, cx),
        AboutSection::Changelog => changelog_section(shell, window, cx),
        AboutSection::Licenses => licenses_section(shell, cx),
        AboutSection::Components => components_section(shell, window, cx),
        AboutSection::Capabilities => capabilities_section(shell, cx),
    };

    div()
        .id("about-panel")
        .test_support()
        .track_focus(shell.overlay_focus())
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(12.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .shadow(crate::theme::overlay_shadow())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "tab" {
                cx.stop_propagation();
                if event.keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
            } else if event.keystroke.key == "escape" {
                cx.stop_propagation();
                this.close_overlay(window, cx);
            }
        }))
        .child(
            div()
                .id("about-header")
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .h(px(48.))
                .px(px(16.))
                .border_b_1()
                .border_color(theme.border)
                .cursor(CursorStyle::OpenHand)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(
                        |this: &mut QraftShell, event: &gpui::MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let viewport = crate::ui::tools::config::viewport_size(window);
                            this.begin_overlay_move(Overlay::About, event.position, viewport, cx);
                        },
                    ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path("grip-horizontal"))
                                .size(px(14.))
                                .text_color(theme.muted_foreground),
                        )
                        .child(
                            div()
                                .text_size(gpui::rems(14.0 / 15.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(i18n::t(lang, "chrome.about.title")),
                        ),
                )
                .child({
                    let focus = shell.row_focus("about-close", cx);
                    div()
                        .id("about-close")
                        .relative()
                        .role(gpui::Role::Button)
                        .track_focus(&focus)
                        .when(focus.is_focused(window), |this| {
                            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 5.))
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .text_color(theme.muted_foreground)
                        .aria_label(i18n::t(lang, "chrome.about.close_aria"))
                        .hover(move |style| style.bg(theme.secondary_hover))
                        .active(move |style| style.bg(theme.secondary_active))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if interaction::handle_tab(event, window, cx) {
                                return;
                            }
                            if interaction::is_activate_key(event) {
                                this.close_overlay(window, cx);
                            }
                        }))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.close_overlay(window, cx)))
                        .child(Icon::empty().path(crate::ui::icon_path("x")).size(px(14.)))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .w(px(MENU_WIDTH))
                        .flex_shrink_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .p(px(8.))
                        .border_r_1()
                        .border_color(theme.border)
                        .children(menu),
                )
                .child(
                    div()
                        .id("about-content")
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(24.))
                        .child(div().mx_auto().max_w(px(768.)).child(content)),
                ),
        )
        .children(resize_handles(cx))
        .into_any_element()
}

/// 四角透明热区（16×16），与 Tauri `DialogResizeHandle` 一致。
fn resize_handles(cx: &Context<QraftShell>) -> Vec<AnyElement> {
    [
        (
            "nw",
            OverlayCorner::NorthWest,
            CursorStyle::ResizeUpLeftDownRight,
        ),
        (
            "ne",
            OverlayCorner::NorthEast,
            CursorStyle::ResizeUpRightDownLeft,
        ),
        (
            "sw",
            OverlayCorner::SouthWest,
            CursorStyle::ResizeUpRightDownLeft,
        ),
        (
            "se",
            OverlayCorner::SouthEast,
            CursorStyle::ResizeUpLeftDownRight,
        ),
    ]
    .into_iter()
    .map(|(id, corner, cursor)| {
        let handle = div()
            .id(gpui::SharedString::from(format!("about-resize-{id}")))
            .absolute()
            .size(px(16.))
            .cursor(cursor)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(
                    move |this: &mut QraftShell, event: &gpui::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let viewport = crate::ui::tools::config::viewport_size(window);
                        this.begin_overlay_resize(
                            Overlay::About,
                            corner,
                            event.position,
                            viewport,
                            cx,
                        );
                    },
                ),
            );
        let handle = match corner {
            OverlayCorner::NorthWest => handle.left_0().top_0(),
            OverlayCorner::NorthEast => handle.right_0().top_0(),
            OverlayCorner::SouthWest => handle.left_0().bottom_0(),
            OverlayCorner::SouthEast => handle.right_0().bottom_0(),
        };
        handle.into_any_element()
    })
    .collect()
}

fn menu_item(
    shell: &QraftShell,
    section: AboutSection,
    label: &'static str,
    icon: &'static str,
    active: bool,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let focus = shell.row_focus(format!("about-menu-{label}"), cx);
    div()
        .id(gpui::SharedString::from(format!("about-menu-{label}")))
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_selected(active)
        .relative()
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(
                div()
                    .absolute()
                    .top(gpui::px(-2.))
                    .left(gpui::px(-2.))
                    .right(gpui::px(-2.))
                    .bottom(gpui::px(-2.))
                    .rounded(gpui::px(8.))
                    .border_2()
                    .border_color(theme.primary.opacity(0.6)),
            )
        })
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            match event.keystroke.key.as_str() {
                "tab" => {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
                "enter" | "space" => this.set_about_section(section, cx),
                "down" => window.focus_next(cx),
                "up" => window.focus_prev(cx),
                _ => {}
            }
        }))
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(32.))
        .px(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .text_size(gpui::rems(14.0 / 15.0))
        .when(active, |this| {
            this.bg(theme.secondary)
                .text_color(theme.foreground)
                .font_weight(gpui::FontWeight::MEDIUM)
        })
        .text_color(if active {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .hover(move |style| style.bg(theme.accent).text_color(theme.foreground))
        .on_click(cx.listener(move |this, _, _, cx| this.set_about_section(section, cx)))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(16.))
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                }),
        )
        .child(div().flex_1().min_w_0().child(label))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn info_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();

    let header = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.))
        .py(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(40.))
                .rounded(px(7.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("code-xml"))
                        .size(px(20.))
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .text_size(gpui::rems(26.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child("Qraft"),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(gpui::rems(1.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "chrome.welcome.hero_title")),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mt(px(4.))
                .child(
                    div()
                        .h(px(26.))
                        .flex()
                        .items_center()
                        .px(px(10.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme.border)
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                )
                .child(
                    Button::new("about-check-update")
                        .small()
                        .secondary()
                        .label(if shell.update_checking() {
                            i18n::t(lang, "settings.checking")
                        } else {
                            i18n::t(lang, "settings.check_update")
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.check_update(window, cx);
                        })),
                ),
        )
        .child(update_status_line(shell, lang, cx));

    let rows = [
        ("chrome.about.item_name", "Qraft".to_string()),
        (
            "chrome.about.item_version",
            format!("v{}", env!("CARGO_PKG_VERSION")),
        ),
        (
            "chrome.about.item_stack",
            "Rust + GPUI + GPUI Kit".to_string(),
        ),
        (
            "chrome.about.item_ui_framework",
            "GPUI (gpui-kit 1.1)".to_string(),
        ),
        (
            "chrome.about.item_update_source",
            "GitHub Releases".to_string(),
        ),
    ];

    let mut table = div()
        .flex()
        .flex_col()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .shadow(crate::theme::card_shadow(theme.background));
    for (index, (key, value)) in rows.into_iter().enumerate() {
        table = table.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .px(px(16.))
                .py(px(8.))
                .when(index > 0, |this| {
                    this.border_t_1().border_color(theme.border)
                })
                .child(
                    div()
                        .text_size(gpui::rems(14.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, key)),
                )
                .child(
                    div()
                        .text_size(gpui::rems(14.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(value),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.info_heading")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "chrome.about.info_desc")),
                ),
        )
        .child(table)
        .child(file_assoc_row(lang, cx))
        .into_any_element()
}

/// 能力边界：显式列出 GPUI 原生壳与 Tauri 版的差异，避免静默降级。
///
/// 该分区只描述“本版交付形态”，不替代 `PORTABLE-README.md` 的详细台账；
/// 新增降级能力时必须同时更新这里与 README，保持用户可见。
fn capabilities_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let rows = [
        ("chrome.about.cap_pdf_title", "chrome.about.cap_pdf_body"),
        (
            "chrome.about.cap_office_title",
            "chrome.about.cap_office_body",
        ),
        (
            "chrome.about.cap_markdown_title",
            "chrome.about.cap_markdown_body",
        ),
        (
            "chrome.about.cap_editor_title",
            "chrome.about.cap_editor_body",
        ),
        (
            "chrome.about.cap_release_title",
            "chrome.about.cap_release_body",
        ),
        ("chrome.about.cap_data_title", "chrome.about.cap_data_body"),
    ];

    let mut list = div().flex().flex_col().gap(px(8.));
    for (index, (title_key, body_key)) in rows.into_iter().enumerate() {
        list = list.child(
            div()
                .id(format!("about-capability-{index}"))
                .test_support()
                .flex()
                .flex_col()
                .gap(px(4.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .px(px(16.))
                .py(px(10.))
                .child(
                    div()
                        .text_size(gpui::rems(13.0 / 15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, title_key)),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, body_key)),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.capabilities_heading")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "chrome.about.capabilities_desc")),
                ),
        )
        .child(list)
        .child(
            div()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted.opacity(0.4))
                .px(px(16.))
                .py(px(10.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "chrome.about.cap_tauri_note")),
        )
        .into_any_element()
}

/// 文件关联行：状态 + 注册 / 撤销按钮（便携版无安装器，用户级 HKCU）。
fn file_assoc_row(lang: Lang, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let registered = crate::boot::file_assoc::is_registered();
    let status_key = if registered {
        "chrome.about.file_assoc_registered"
    } else {
        "chrome.about.file_assoc_not_registered"
    };
    let action_key = if registered {
        "chrome.about.file_assoc_unregister"
    } else {
        "chrome.about.file_assoc_register"
    };
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .px(px(16.))
        .py(px(8.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "chrome.about.item_file_assoc")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(if registered {
                            theme.success
                        } else {
                            theme.muted_foreground
                        })
                        .child(i18n::t(lang, status_key)),
                ),
        )
        .child(
            Button::new("about-file-assoc-toggle")
                .small()
                .secondary()
                .label(i18n::t(lang, action_key))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.toggle_file_associations(window, cx);
                })),
        )
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn changelog_section(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let count = about::generated::VERSIONS.len().to_string();

    let mut list = div().flex().flex_col().gap(px(8.));
    for (index, version) in about::generated::VERSIONS.iter().enumerate() {
        list = list.child(version_card(
            shell,
            version,
            index,
            shell.about_expanded() == Some(index),
            window,
            cx,
        ));
    }

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.changelog_heading")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t_with(
                            lang,
                            "chrome.about.changelog_desc",
                            &[("count", &count)],
                        )),
                ),
        )
        .child(list)
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn version_card(
    shell: &QraftShell,
    version: &Version,
    index: usize,
    expanded: bool,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let title = format!("v{}", version.version);
    let summary = match lang {
        Lang::ZhCn => version.summary_zh,
        Lang::EnUs => version.summary_en,
    };
    let focus = shell.row_focus(format!("about-changelog-{index}"), cx);

    let mut card = div()
        .id(gpui::SharedString::from(format!("changelog-{index}")))
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .id(gpui::SharedString::from(format!(
                    "changelog-header-{index}"
                )))
                .relative()
                .flex()
                .items_center()
                .gap(px(8.))
                .role(gpui::Role::Button)
                .aria_label(title.clone())
                .aria_expanded(expanded)
                .track_focus(&focus)
                .when(focus.is_focused(window), |this| {
                    this.child(interaction::focus_ring(theme.primary.opacity(0.6), 4.))
                })
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if interaction::handle_tab(event, window, cx) {
                        return;
                    }
                    if interaction::is_activate_key(event) {
                        this.toggle_about_version(index, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_about_version(index, cx)))
                .child(
                    div()
                        .text_size(gpui::rems(13.0 / 15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(18.))
                        .flex()
                        .items_center()
                        .px(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme.border)
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(version.date),
                )
                .child(div().flex_1())
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(if expanded {
                            "chevron-up"
                        } else {
                            "chevron-down"
                        }))
                        .size(px(14.))
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(summary),
        );

    if expanded {
        let mut changes = div().flex().flex_col().gap(px(6.)).mt(px(4.));
        for change in version.changes {
            // 与 Tauri Badge 变体一致：feature=primary 实底、fix=destructive 实底、
            // refactor=secondary、chore=outline。
            let (key, bg, fg, outline) = match change.category {
                "feature" => (
                    "chrome.about.cat_feature",
                    theme.primary,
                    gpui::white(),
                    false,
                ),
                "fix" => ("chrome.about.cat_fix", theme.danger, gpui::white(), false),
                "refactor" => (
                    "chrome.about.cat_refactor",
                    theme.secondary,
                    theme.foreground,
                    false,
                ),
                _ => (
                    "chrome.about.cat_chore",
                    theme.background,
                    theme.muted_foreground,
                    true,
                ),
            };
            let description = match lang {
                Lang::ZhCn => change.description_zh,
                Lang::EnUs => change.description_en,
            };
            changes = changes.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .h(px(18.))
                            .flex()
                            .items_center()
                            .px(px(6.))
                            .rounded(px(6.))
                            .bg(bg)
                            .when(outline, |this| this.border_1().border_color(theme.border))
                            .text_size(gpui::rems(11.0 / 15.0))
                            .text_color(fg)
                            .child(i18n::t(lang, key)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .line_height(px(18.))
                            .text_color(theme.foreground)
                            .child(description),
                    ),
            );
        }
        card = card.child(changes);
    }

    card.into_any_element()
}

fn licenses_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();

    let mut list = div()
        .flex()
        .flex_col()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background);
    for (index, license) in about::generated::LICENSES.iter().enumerate() {
        list = list.child(license_row(license, index, theme, lang));
    }

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.licenses_heading")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "chrome.about.licenses_desc")),
                ),
        )
        .child(list)
        .into_any_element()
}

fn license_row(
    license: &License,
    index: usize,
    theme: &gpui::component::Theme,
    lang: Lang,
) -> AnyElement {
    div()
        .id(gpui::SharedString::from(format!("license-{index}")))
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(14.))
        .py(px(8.))
        .when(index > 0, |this| {
            this.border_t_1().border_color(theme.border)
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.foreground)
                .child(license.name),
        )
        .child(
            div()
                .text_size(gpui::rems(11.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(license.license),
        )
        .when_some(license.homepage, |this, homepage| {
            this.child(
                div()
                    .id(gpui::SharedString::from(format!("license-link-{index}")))
                    .text_size(gpui::rems(11.0 / 15.0))
                    .text_color(theme.primary)
                    .hover(move |style| style.text_color(theme.primary.opacity(0.8)))
                    .on_click(move |_, _, _| {
                        crate::boot::link::open_external(homepage);
                    })
                    .child(i18n::t(lang, "chrome.about.homepage_label")),
            )
        })
        .into_any_element()
}

fn components_section(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let frontend = about::generated::COMPONENTS
        .iter()
        .filter(|component| component.source == "frontend")
        .count();
    let rust = about::generated::COMPONENTS
        .iter()
        .filter(|component| component.source == "rust")
        .count();
    let total = about::generated::COMPONENTS.len();
    let desc = i18n::t_with(
        lang,
        "chrome.about.components_desc",
        &[
            ("frontend", &frontend.to_string()),
            ("rust", &rust.to_string()),
            ("total", &total.to_string()),
        ],
    );

    let show_rust = shell.about_components_rust();
    let source = if show_rust { "rust" } else { "frontend" };
    let mut rows = div()
        .flex()
        .flex_col()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background);
    for (index, component) in about::generated::COMPONENTS
        .iter()
        .filter(|component| component.source == source)
        .enumerate()
    {
        rows = rows.child(component_row(
            shell, component, index, theme, lang, window, cx,
        ));
    }

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.components_heading")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(desc),
                ),
        )
        .child(
            div()
                .flex()
                .self_start()
                .items_center()
                .gap(px(2.))
                .h(px(36.))
                .p(px(3.))
                .rounded(px(12.))
                .bg(theme.muted)
                .child(components_tab(
                    shell,
                    false,
                    "layers",
                    "chrome.about.tab_frontend",
                    !show_rust,
                    window,
                    cx,
                ))
                .child(components_tab(
                    shell,
                    true,
                    "cog",
                    "chrome.about.tab_rust",
                    show_rust,
                    window,
                    cx,
                )),
        )
        .child(rows)
        .into_any_element()
}

/// 开源组件页签：muted 容器 + 选中白底阴影（Tauri `TabsList` 同形）。
fn components_tab(
    shell: &QraftShell,
    is_rust: bool,
    icon: &'static str,
    label_key: &'static str,
    active: bool,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let focus = shell.row_focus(
        format!(
            "about-components-tab-{}",
            if is_rust { "rust" } else { "frontend" }
        ),
        cx,
    );
    div()
        .id(if is_rust {
            "about-components-rust"
        } else {
            "about-components-frontend"
        })
        .relative()
        .role(gpui::Role::Tab)
        .aria_label(i18n::t(shell.lang(), label_key))
        .aria_selected(active)
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 7.))
        })
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(30.))
        .px(px(12.))
        .rounded(px(7.))
        .text_size(gpui::rems(14.0 / 15.0))
        .text_color(if active {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .when(active, |this| {
            this.bg(theme.background).shadow(vec![
                gpui::BoxShadow::new(gpui::px(0.), gpui::px(1.), gpui::black().opacity(0.08))
                    .blur_radius(gpui::px(2.)),
            ])
        })
        .when(!active, |this| {
            this.hover(move |style| style.text_color(theme.foreground))
        })
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if interaction::handle_tab(event, window, cx) {
                return;
            }
            if interaction::is_activate_key(event) {
                this.set_about_components_rust(is_rust, cx);
            }
        }))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.set_about_components_rust(is_rust, cx);
        }))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(16.))
                .text_color(if active {
                    theme.primary
                } else {
                    theme.muted_foreground
                }),
        )
        .child(i18n::t(shell.lang(), label_key))
        .into_any_element()
}

/// 开源组件行：名称/描述 + 版本/许可证徽标，点击展开仓库与主页。
#[allow(clippy::too_many_lines)]
fn component_row(
    shell: &QraftShell,
    component: &Component,
    index: usize,
    theme: &gpui::component::Theme,
    lang: Lang,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let description = match lang {
        Lang::ZhCn => component.description_zh,
        Lang::EnUs => component.description_en,
    };
    let expanded = shell.about_component_expanded() == Some(index);
    let version = format!("v{}", component.version);
    let focus = shell.row_focus(format!("about-component-{index}"), cx);
    let head = div()
        .id(gpui::SharedString::from(format!("component-{index}")))
        .relative()
        .role(gpui::Role::Button)
        .aria_label(component.name)
        .aria_expanded(expanded)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(14.))
        .py(px(10.))
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 4.))
        })
        .when(index > 0, |this| {
            this.border_t_1().border_color(theme.border)
        })
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if interaction::handle_tab(event, window, cx) {
                return;
            }
            if interaction::is_activate_key(event) {
                this.toggle_about_component(index, cx);
            }
        }))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_about_component(index, cx)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(gpui::rems(14.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(component.name),
                )
                .child(
                    div()
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(description),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(18.))
                        .px(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme.border)
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(version),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(18.))
                        .px(px(6.))
                        .rounded(px(6.))
                        .bg(theme.muted)
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(component.license),
                )
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(if expanded {
                            "chevron-up"
                        } else {
                            "chevron-down"
                        }))
                        .size(px(14.))
                        .text_color(theme.muted_foreground),
                ),
        );

    let details = expanded.then(|| {
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(14.))
            .pb(px(10.))
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.muted_foreground);
        if let Some(repository) = component.repository {
            body = body.child(detail_link(
                "chrome.about.repo_label",
                repository,
                theme,
                lang,
                index,
                "repo",
                &shell.row_focus(format!("about-component-repo-{index}"), cx),
                window,
                cx,
            ));
        }
        if let Some(homepage) = component.homepage {
            body = body.child(detail_link(
                "chrome.about.homepage_label",
                homepage,
                theme,
                lang,
                index,
                "home",
                &shell.row_focus(format!("about-component-home-{index}"), cx),
                window,
                cx,
            ));
        }
        body.child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.license_label")),
                )
                .child(component.license),
        )
    });

    div()
        .flex()
        .flex_col()
        .child(head)
        .children(details)
        .into_any_element()
}

/// 组件详情里的一行「标签: 链接」。
#[allow(clippy::too_many_arguments)]
fn detail_link(
    label_key: &'static str,
    url: &'static str,
    theme: &gpui::component::Theme,
    lang: Lang,
    index: usize,
    suffix: &'static str,
    focus: &gpui::FocusHandle,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .flex_shrink_0()
                .text_color(theme.foreground)
                .child(i18n::t(lang, label_key)),
        )
        .child(
            div()
                .id(gpui::SharedString::from(format!(
                    "component-{suffix}-{index}"
                )))
                .relative()
                .role(gpui::Role::Link)
                .aria_label(url)
                .min_w_0()
                .overflow_hidden()
                .text_color(theme.primary)
                .track_focus(focus)
                .when(focus.is_focused(window), |this| {
                    this.child(interaction::focus_ring(theme.primary.opacity(0.6), 4.))
                })
                .hover(move |style| style.text_color(theme.primary.opacity(0.8)))
                .on_key_down(cx.listener(move |_this, event: &KeyDownEvent, window, cx| {
                    if interaction::handle_tab(event, window, cx) {
                        return;
                    }
                    if interaction::is_activate_key(event) {
                        crate::boot::link::open_external(url);
                    }
                }))
                .on_click(move |_, _, _| {
                    crate::boot::link::open_external(url);
                })
                .child(url),
        )
        .into_any_element()
}
