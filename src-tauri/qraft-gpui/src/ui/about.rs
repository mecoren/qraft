//! 关于面板：应用信息 / 更新日志 / 开源许可 / 开源组件。
//!
//! 结构与 Tauri `AboutDialog.tsx` 对齐：920×640 模态、左侧四分区菜单、
//! 右侧滚动内容。更新日志、许可与组件数据来自 `scripts/gen-gpui-about.mjs`
//! 生成物（与前端 `changelog.ts` / `AboutDialog.tsx` 同源）。

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};

use crate::about::{self, Component, License, Version};
use crate::i18n::{self, Lang};
use crate::ui::shell::{AboutSection, Overlay, OverlayCorner, QraftShell};

/// 默认尺寸与最小尺寸（与 Tauri `AboutDialog.tsx` 一致）。
pub const DEFAULT_SIZE: (f32, f32) = (920., 640.);
pub const MIN_SIZE: (f32, f32) = (560., 420.);
const MENU_WIDTH: f32 = 176.;
const RELEASES_URL: &str = "https://github.com/mecoren/qraft/releases";

/// 人类可读字节数（更新包大小）。
#[allow(clippy::cast_precision_loss)]
fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// 更新检查结果行：状态文字 + 需要时给出手动下载入口。
fn update_status_line(shell: &QraftShell, lang: Lang, cx: &Context<QraftShell>) -> AnyElement {
    use crate::ui::shell::UpdateStatus;

    let theme = cx.theme();
    let mut row = div().flex().items_center().gap(px(8.)).text_size(px(11.));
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

/// 发现新版本时的更新卡片（Tauri 更新弹窗的手动下载模式）。
///
/// GPUI 壳不内嵌签名校验后的自动安装，因此按钮为「前往 GitHub 下载整包」；
/// 其余交互（版本、当前版本、更新说明、稍后再说、打开 Releases）与 Tauri 一致。
fn update_card(shell: &QraftShell, lang: Lang, cx: &Context<QraftShell>) -> Option<AnyElement> {
    use crate::ui::shell::UpdateStatus;

    let UpdateStatus::Available(info) = shell.update_status()? else {
        return None;
    };
    let theme = cx.theme();
    let notes = info.notes.clone().unwrap_or_default();
    let url = info.url.clone();

    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.primary.opacity(0.35))
        .bg(theme.popover)
        .p(px(12.))
        .child(
            div()
                .text_size(px(13.))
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
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(i18n::t_with(
                    lang,
                    "settings.current_version",
                    &[("version", env!("CARGO_PKG_VERSION"))],
                )),
        );
    if !notes.is_empty() {
        card = card.child(
            div()
                .id("about-update-notes")
                .max_h(px(120.))
                .overflow_y_scroll()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .p(px(8.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(notes),
        );
    }
    card = card.child(
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(6.))
            .child(
                Button::new("about-update-later")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "settings.later"))
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_update(cx))),
            )
            .child(
                Button::new("about-update-open-releases")
                    .small()
                    .outline()
                    .label(i18n::t(lang, "settings.open_releases"))
                    .on_click(|_, _, _| {
                        crate::boot::link::open_external(RELEASES_URL);
                    }),
            )
            .child(
                Button::new("about-update-download")
                    .small()
                    .primary()
                    .label(i18n::t(lang, "settings.go_download"))
                    .on_click(move |_, _, _| {
                        crate::boot::link::open_external(url.as_deref().unwrap_or(RELEASES_URL));
                    }),
            ),
    );
    Some(card.into_any_element())
}

/// 渲染关于面板（遮罩由 `overlays` 负责）。
#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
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
            };
            menu_item(
                *section,
                i18n::t(lang, key),
                icon,
                shell.about_section() == *section,
                cx,
            )
        })
        .collect::<Vec<_>>();

    let content = match shell.about_section() {
        AboutSection::Info => info_section(shell, cx),
        AboutSection::Changelog => changelog_section(shell, cx),
        AboutSection::Licenses => licenses_section(shell, cx),
        AboutSection::Components => components_section(shell, cx),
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
        .bg(theme.popover)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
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
                                .text_size(px(14.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(i18n::t(lang, "chrome.about.title")),
                        ),
                )
                .child(
                    div()
                        .id("about-close")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(26.))
                        .rounded(px(5.))
                        .text_color(theme.muted_foreground)
                        .aria_label(i18n::t(lang, "chrome.about.close_aria"))
                        .hover(move |style| style.bg(theme.secondary_hover))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.close_overlay(window, cx)))
                        .child(Icon::empty().path(crate::ui::icon_path("x")).size(px(14.))),
                ),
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
                        .bg(theme.muted.opacity(0.3))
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
    section: AboutSection,
    label: &'static str,
    icon: &'static str,
    active: bool,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(gpui::SharedString::from(format!("about-menu-{label}")))
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_selected(active)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(36.))
        .px(px(12.))
        .rounded(px(6.))
        .text_size(px(14.))
        .when(active, |this| this.bg(theme.primary.opacity(0.12)))
        .text_color(if active {
            theme.primary
        } else {
            theme.foreground
        })
        .hover(move |style| style.bg(theme.secondary))
        .on_click(cx.listener(move |this, _, _, cx| this.set_about_section(section, cx)))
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
                .size(px(80.))
                .rounded(px(16.))
                .p(px(12.))
                .bg(theme.muted.opacity(0.5))
                .shadow(crate::theme::card_shadow(theme.background))
                .child(
                    Icon::empty()
                        .path("brand/logo.svg")
                        .size(px(56.))
                        .text_color(theme.foreground),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child("Qraft"),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(px(12.))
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
                        .h(px(24.))
                        .flex()
                        .items_center()
                        .px(px(10.))
                        .rounded(px(12.))
                        .bg(theme.muted)
                        .text_size(px(12.))
                        .text_color(theme.foreground)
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
        .child(update_status_line(shell, lang, cx))
        .children(update_card(shell, lang, cx));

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
            "GPUI (gpui-kit 0.12)".to_string(),
        ),
        (
            "chrome.about.item_update_source",
            "GitHub Releases".to_string(),
        ),
    ];

    let mut table = div()
        .flex()
        .flex_col()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background);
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
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, key)),
                )
                .child(
                    div()
                        .text_size(px(12.))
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
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.info_heading")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "chrome.about.info_desc")),
                ),
        )
        .child(table)
        .child(file_assoc_row(lang, cx))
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
        .rounded(px(8.))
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
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "chrome.about.item_file_assoc")),
                )
                .child(
                    div()
                        .text_size(px(11.))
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
fn changelog_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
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
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.changelog_heading")),
                )
                .child(
                    div()
                        .text_size(px(12.))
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
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let title = format!("v{}", version.version);
    let summary = match lang {
        Lang::ZhCn => version.summary_zh,
        Lang::EnUs => version.summary_en,
    };

    let mut card = div()
        .id(gpui::SharedString::from(format!("changelog-{index}")))
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .id(gpui::SharedString::from(format!(
                    "changelog-header-{index}"
                )))
                .flex()
                .items_center()
                .gap(px(8.))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_about_version(index, cx)))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(version.date),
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
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(summary),
        );

    if expanded {
        let mut changes = div().flex().flex_col().gap(px(6.)).mt(px(4.));
        for change in version.changes {
            let (key, color) = match change.category {
                "feature" => ("chrome.about.cat_feature", theme.success),
                "fix" => ("chrome.about.cat_fix", theme.danger),
                "refactor" => ("chrome.about.cat_refactor", theme.primary),
                _ => ("chrome.about.cat_chore", theme.muted_foreground),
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
                            .rounded(px(4.))
                            .bg(color.opacity(0.15))
                            .text_size(px(10.))
                            .text_color(color)
                            .child(i18n::t(lang, key)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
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
        .rounded(px(8.))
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
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.licenses_heading")),
                )
                .child(
                    div()
                        .text_size(px(12.))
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
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(license.name),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(license.license),
        )
        .when_some(license.homepage, |this, homepage| {
            this.child(
                div()
                    .id(gpui::SharedString::from(format!("license-link-{index}")))
                    .text_size(px(11.))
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

fn components_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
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

    let mut list = div().flex().flex_col().gap(px(16.));
    for (source, label_key) in [
        ("frontend", "chrome.about.tab_frontend"),
        ("rust", "chrome.about.tab_rust"),
    ] {
        let items: Vec<&Component> = about::generated::COMPONENTS
            .iter()
            .filter(|component| component.source == source)
            .collect();
        if items.is_empty() {
            continue;
        }
        let mut rows = div()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.background);
        for (index, component) in items.iter().enumerate() {
            rows = rows.child(component_row(component, index, theme, lang));
        }
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, label_key)),
                )
                .child(rows),
        );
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
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "chrome.about.components_heading")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(desc),
                ),
        )
        .child(list)
        .into_any_element()
}

fn component_row(
    component: &Component,
    index: usize,
    theme: &gpui::component::Theme,
    lang: Lang,
) -> AnyElement {
    let description = match lang {
        Lang::ZhCn => component.description_zh,
        Lang::EnUs => component.description_en,
    };
    let link = component.repository.or(component.homepage);
    div()
        .id(gpui::SharedString::from(format!("component-{index}")))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(14.))
        .py(px(8.))
        .when(index > 0, |this| {
            this.border_t_1().border_color(theme.border)
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_family("monospace")
                                .text_color(theme.foreground)
                                .child(component.name),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.muted_foreground)
                                .child(component.version),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(description),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(10.))
                .text_color(theme.muted_foreground)
                .child(component.license),
        )
        .when_some(link, |this, link| {
            this.child(
                div()
                    .id(gpui::SharedString::from(format!("component-link-{index}")))
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(theme.primary)
                    .on_click(move |_, _, _| {
                        crate::boot::link::open_external(link);
                    })
                    .child(i18n::t(lang, "chrome.about.repo_label")),
            )
        })
        .into_any_element()
}
