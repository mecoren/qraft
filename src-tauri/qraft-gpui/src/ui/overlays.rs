//! 全局浮层：命令面板（Ctrl+K）、设置（Ctrl+,）与关于。
//!
//! 三者共用同一套「遮罩 + 居中面板 + Esc 关闭」骨架，同一时刻只开一个
//! （`QraftShell::overlay` 单槽位）。设置/关于面板自己持有焦点，Esc 走
//! `capture_key_down`，不依赖 gpui-component 的 Dialog 栈；M2 换成正式
//! 模态栈时只需替换外壳，内容函数可原样复用。

use gpui::component::input::Input;
use gpui::component::{ActiveTheme, Icon, IconName, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, hsla, px,
};

use crate::i18n::{self, Lang};
use crate::theme::{self, PaletteId};
use crate::ui::shell::{Overlay, QraftShell};

const COMMAND_PALETTE_WIDTH: f32 = 640.;
const COMMAND_PALETTE_HEIGHT: f32 = 440.;
const SETTINGS_WIDTH: f32 = 720.;
const SETTINGS_HEIGHT: f32 = 560.;
const ABOUT_WIDTH: f32 = 520.;
const ABOUT_HEIGHT: f32 = 400.;

/// 渲染当前浮层（含遮罩）。
pub fn render(
    shell: &QraftShell,
    overlay: Overlay,
    _window: &mut Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let panel = match overlay {
        Overlay::CommandPalette => command_palette(shell, cx),
        Overlay::Settings => settings(shell, cx),
        Overlay::About => about(shell, cx),
    };

    div()
        .id("qraft-overlay")
        .test_support()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(hsla(0., 0., 0., 0.35))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.close_overlay(window, cx);
            }),
        )
        .child(panel)
        .into_any_element()
}

/// 面板骨架：固定宽高、圆角边框、焦点与 Esc 处理。
fn panel(
    id: &'static str,
    width: f32,
    height: f32,
    shell: &QraftShell,
    cx: &Context<QraftShell>,
    is_palette: bool,
) -> impl ParentElement + IntoElement {
    let theme = cx.theme();
    div()
        .id(id)
        .test_support()
        .track_focus(shell.overlay_focus())
        .w(px(width))
        .h(px(height))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(10.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            match event.keystroke.key.as_str() {
                "escape" => {
                    cx.stop_propagation();
                    this.close_overlay(window, cx);
                }
                "down" if is_palette => {
                    cx.stop_propagation();
                    this.move_palette_selection(1, cx);
                }
                "up" if is_palette => {
                    cx.stop_propagation();
                    this.move_palette_selection(-1, cx);
                }
                "enter" if is_palette => {
                    cx.stop_propagation();
                    this.confirm_palette(window, cx);
                }
                _ => {}
            }
        }))
}

fn close_button(
    id: &'static str,
    muted: Hsla,
    hover: Hsla,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.))
        .rounded(px(5.))
        .text_color(muted)
        .hover(move |style| style.bg(hover))
        .on_click(cx.listener(|this, _, window, cx| this.close_overlay(window, cx)))
        .child(Icon::new(IconName::Close).size(px(14.)))
}

fn header(
    title: &'static str,
    close_id: &'static str,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .px(px(16.))
        .py(px(10.))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .text_size(px(14.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.foreground)
                .child(title),
        )
        .child(close_button(
            close_id,
            theme.muted_foreground,
            theme.secondary_hover,
            cx,
        ))
}

fn section_title(
    title: &'static str,
    description: &'static str,
    theme: &gpui::component::Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.foreground)
                .child(title),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(description),
        )
}

// ---------------------------------------------------------------------------
// 命令面板
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)] // 单一视图树，拆分会割裂布局阅读顺序
fn command_palette(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let results = shell.palette_results();
    let selected = shell.palette_selection();
    let lang = shell.lang();

    let mut list = div()
        .id("command-palette-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .py(px(4.));

    if results.is_empty() {
        list = list.child(
            div()
                .id("command-palette-empty")
                .test_support()
                .h(px(180.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "chrome.palette.no_match")),
        );
    } else {
        for (index, entry) in results.iter().enumerate() {
            let is_selected = index == selected;
            let background = if is_selected {
                theme.accent
            } else {
                theme.popover
            };
            let name_color = if is_selected {
                theme.accent_foreground
            } else {
                theme.foreground
            };
            let category_key = format!("catalog.categories.{}", entry.category.id());
            let id = entry.id;

            list = list.child(
                div()
                    .id(format!("palette-item-{id}"))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(44.))
                    .mx(px(6.))
                    .px(px(10.))
                    .rounded(px(5.))
                    .bg(background)
                    .hover(move |style| style.bg(theme.accent))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(name_color)
                                    .child(crate::catalog::name(entry, lang)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted_foreground)
                                    .child(crate::catalog::description(entry, lang)),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, &category_key)),
                    ),
            );
        }
    }

    let count = results.len();
    let footer = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .px(px(16.))
        .py(px(8.))
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .child(i18n::t(lang, "chrome.palette.footer_hint"))
        .child(i18n::t_with(
            lang,
            "chrome.command_footer.count",
            &[("count", &count.to_string())],
        ));

    panel(
        "command-palette",
        COMMAND_PALETTE_WIDTH,
        COMMAND_PALETTE_HEIGHT,
        shell,
        cx,
        true,
    )
    .child(
        div()
            .flex_shrink_0()
            .p(px(10.))
            .border_b_1()
            .border_color(theme.border)
            .child(Input::new(shell.palette_input()).small().w_full()),
    )
    .child(list)
    .child(footer)
    .into_any_element()
}

// ---------------------------------------------------------------------------
// 设置
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)] // 单一视图树，拆分会割裂布局阅读顺序
fn settings(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let active = shell.palette();

    let mut palettes = div().flex().flex_wrap().gap(px(8.));
    for palette in PaletteId::ALL {
        palettes = palettes.child(palette_card(palette, active, lang, cx));
    }

    let mut shortcuts = div().flex().flex_col().gap(px(4.));
    for (keys, key) in [
        ("Ctrl+B", "settings.sc_toggle_sidebar"),
        ("Ctrl+K", "settings.sc_open_command_palette"),
        ("Ctrl+,", "settings.sc_toggle_settings"),
        ("Ctrl+Shift+F", "settings.sc_global_search"),
    ] {
        shortcuts = shortcuts.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .h(px(24.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, key)),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(theme.foreground)
                        .child(keys),
                ),
        );
    }

    let content = div()
        .id("settings-content")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .child(section_title(
            i18n::t(lang, "settings.theme_title"),
            i18n::t(lang, "settings.theme_desc"),
            theme,
        ))
        .child(palettes)
        .child(section_title(
            i18n::t(lang, "settings.language_label"),
            "",
            theme,
        ))
        .child(
            div()
                .flex()
                .gap(px(6.))
                .child(language_button(shell, Lang::ZhCn, "简体中文", theme, cx))
                .child(language_button(shell, Lang::EnUs, "English", theme, cx)),
        )
        .child(section_title(
            i18n::t(lang, "settings.shortcut_title"),
            i18n::t(lang, "settings.shortcut_desc"),
            theme,
        ))
        .child(shortcuts)
        .child(
            div()
                .id("settings-about-row")
                .test_support()
                .flex()
                .items_center()
                .justify_between()
                .h(px(30.))
                .px(px(8.))
                .rounded(px(5.))
                .bg(theme.secondary)
                .text_size(px(12.))
                .text_color(theme.foreground)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_overlay(Overlay::About, window, cx);
                }))
                .child(i18n::t(lang, "chrome.about.title"))
                .child(Icon::new(IconName::Info).size(px(14.))),
        );

    panel(
        "settings-overlay",
        SETTINGS_WIDTH,
        SETTINGS_HEIGHT,
        shell,
        cx,
        false,
    )
    .child(header(
        i18n::t(lang, "settings.title"),
        "settings-close",
        cx,
    ))
    .child(content)
    .into_any_element()
}

fn palette_card(
    palette: PaletteId,
    active: PaletteId,
    lang: Lang,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let is_active = palette == active;
    let background = theme::token(palette, "background").unwrap_or(theme.background);
    let primary = theme::token(palette, "primary").unwrap_or(theme.primary);
    let sidebar = theme::token(palette, "sidebar").unwrap_or(theme.sidebar);
    let name_key = palette_name_key(palette);

    div()
        .id(format!("palette-{}", palette.as_str()))
        .test_support()
        .flex_1()
        .min_w(px(196.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(6.))
        .border_1()
        .border_color(if is_active {
            theme.primary
        } else {
            theme.border
        })
        .bg(if is_active {
            theme.secondary
        } else {
            theme.popover
        })
        .on_click(cx.listener(move |this, _, _, cx| this.set_palette(palette, cx)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, name_key)),
                )
                .when(is_active, |this| {
                    this.child(
                        Icon::new(IconName::Check)
                            .size(px(13.))
                            .text_color(theme.primary),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(swatch(background, theme.border))
                .child(swatch(primary, theme.border))
                .child(swatch(sidebar, theme.border)),
        )
}

fn language_button(
    shell: &QraftShell,
    lang: Lang,
    label: &'static str,
    theme: &gpui::component::Theme,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let is_active = shell.lang() == lang;
    let id = match lang {
        Lang::ZhCn => "language-zh",
        Lang::EnUs => "language-en",
    };
    div()
        .id(id)
        .test_support()
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .border_color(if is_active {
            theme.primary
        } else {
            theme.border
        })
        .bg(if is_active {
            theme.primary
        } else {
            theme.secondary
        })
        .text_size(px(12.))
        .text_color(if is_active {
            theme.primary_foreground
        } else {
            theme.secondary_foreground
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            this.set_language(lang, window, cx);
        }))
        .child(label)
}

const fn palette_name_key(palette: PaletteId) -> &'static str {
    match palette {
        PaletteId::Default => "chrome.palette_name.default",
        PaletteId::Obsidian => "chrome.palette_name.obsidian",
        PaletteId::DeepSea => "chrome.palette_name.deep_sea",
        PaletteId::Twilight => "chrome.palette_name.twilight",
        PaletteId::EmeraldNight => "chrome.palette_name.emerald_night",
        PaletteId::Daylight => "chrome.palette_name.daylight",
        PaletteId::Custom => "chrome.palette_name.custom",
    }
}

fn swatch(color: Hsla, border: Hsla) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .size(px(14.))
        .rounded(px(3.))
        .border_1()
        .border_color(border)
        .bg(color)
}

// ---------------------------------------------------------------------------
// 关于
// ---------------------------------------------------------------------------

fn about(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let data_dir = qraft_runtime::paths::config_dir().display().to_string();

    let content = div()
        .id("about-content")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(20.))
        .child(
            div()
                .text_size(px(22.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.foreground)
                .child("Qraft"),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
        )
        .child(
            div()
                .w(px(96.))
                .px(px(8.))
                .py(px(2.))
                .rounded(px(999.))
                .bg(theme.secondary)
                .text_size(px(10.))
                .text_color(theme.primary)
                .child(i18n::t(lang, "chrome.gpui.preview_badge")),
        )
        .child(info_row(
            i18n::t(lang, "chrome.about.item_stack"),
            i18n::t(lang, "chrome.gpui.about_stack"),
            theme,
        ))
        .child(info_row(
            i18n::t(lang, "chrome.gpui.about_data_dir"),
            &data_dir,
            theme,
        ))
        .child(
            div()
                .mt(px(4.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "chrome.welcome.tagline")),
        );

    panel("about-overlay", ABOUT_WIDTH, ABOUT_HEIGHT, shell, cx, false)
        .child(header(
            i18n::t(lang, "chrome.about.title"),
            "about-close",
            cx,
        ))
        .child(content)
        .into_any_element()
}

fn info_row(label: &'static str, value: &str, theme: &gpui::component::Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(value.to_string()),
        )
}
