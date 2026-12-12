//! 设置面板（Ctrl+,）：880×620 模态，左侧菜单 + 右侧分区内容。
//!
//! 结构对齐 Tauri `SettingsDialog.tsx` / `SettingsPanel.tsx`：
//! 主题（跟随系统 + 调色板 + 自定义 accent）、字体（界面/代码字体、字号档位、
//! 字重、预览）、通用（最大历史数、清空前确认、语言、剪贴板智能检测）、
//! 工具设置（编辑器展示 / 命名风格 / JSON 缩进）、快捷键（27 项可录制）。
//!
//! 数据契约：通用 / 编辑器 / 快捷键写入 `config.json`（与 Tauri 共用）；
//! 主题调色板与字体族写入 `prefs.json`（Tauri 侧对应 localStorage）。

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::color_picker::ColorPicker;
use gpui::component::input::Input;
use gpui::component::scroll::ScrollableElement as _;
use gpui::component::select::Select;
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::catalog;
use crate::i18n::{self, Lang};
use crate::logic::naming;
use crate::theme::{self, PaletteId};
use crate::ui::interaction;
use crate::ui::shell::{Overlay, OverlayCorner, QraftShell, SettingsMenu, ToolsTab};

/// 默认尺寸与最小尺寸（与 Tauri `SettingsDialog.tsx` 一致）。
pub const DEFAULT_SIZE: (f32, f32) = (880., 620.);
pub const MIN_SIZE: (f32, f32) = (520., 400.);
const MENU_WIDTH: f32 = 208.;

/// 渲染设置面板（含遮罩由 `overlays` 负责）。
#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, window: &mut Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();

    let menu = SettingsMenu::ALL
        .iter()
        .map(|item| {
            let (key, icon) = match item {
                SettingsMenu::Theme => ("settings.theme_title", "palette"),
                SettingsMenu::Font => ("settings.font_title", "type"),
                SettingsMenu::General => ("settings.general_title", "sliders-horizontal"),
                SettingsMenu::Tools => ("settings.tools_title", "wrench"),
                SettingsMenu::Shortcuts => ("settings.shortcut_title", "keyboard"),
            };
            menu_item(
                shell,
                *item,
                i18n::t(lang, key),
                icon,
                shell.settings_menu() == *item,
                window,
                cx,
            )
        })
        .collect::<Vec<_>>();

    let content = match shell.settings_menu() {
        SettingsMenu::Theme => theme_section(shell, window, cx),
        SettingsMenu::Font => font_section(shell, cx),
        SettingsMenu::General => general_section(shell, cx),
        SettingsMenu::Tools => tools_section(shell, window, cx),
        SettingsMenu::Shortcuts => shortcuts_section(shell, cx),
    };

    div()
        .id("settings-panel")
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
                .id("settings-header")
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .h(px(48.))
                .px(px(16.))
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.muted.opacity(0.3))
                .cursor(CursorStyle::OpenHand)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(
                        |this: &mut QraftShell, event: &gpui::MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let viewport = crate::ui::tools::config::viewport_size(window);
                            this.begin_overlay_move(
                                Overlay::Settings,
                                event.position,
                                viewport,
                                cx,
                            );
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
                                .child(i18n::t(lang, "settings.title")),
                        )
                        .children(shell.settings_anchor().and_then(|anchor| {
                            let field = catalog::SETTING_FIELDS.iter().find(|field| {
                                field.menu_id == shell.settings_menu().id() && field.key == anchor
                            })?;
                            let title = match lang {
                                Lang::ZhCn => field.title_zh,
                                Lang::EnUs => field.title_en,
                            };
                            Some(
                                div()
                                    .id("settings-anchor-pill")
                                    .test_support()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(4.))
                                    .bg(theme.primary.opacity(0.12))
                                    .text_size(px(11.))
                                    .text_color(theme.primary)
                                    .child(title),
                            )
                        })),
                )
                .child({
                    let focus = shell.row_focus("settings-close", cx);
                    div()
                        .id("settings-close")
                        .relative()
                        .role(gpui::Role::Button)
                        .track_focus(&focus)
                        .when(focus.is_focused(window), |this| {
                            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 5.))
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(26.))
                        .rounded(px(5.))
                        .text_color(theme.muted_foreground)
                        .aria_label(i18n::t(lang, "chrome.settings_dialog.close_aria"))
                        .hover_fills_in_place()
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
                        .bg(theme.muted.opacity(0.3))
                        .border_r_1()
                        .border_color(theme.border)
                        .children(menu),
                )
                .child(
                    div()
                        .id("settings-content")
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(shell.settings_scroll())
                        .vertical_scrollbar(shell.settings_scroll())
                        .p(px(24.))
                        .child(content),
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
            .id(gpui::SharedString::from(format!("settings-resize-{id}")))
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
                            Overlay::Settings,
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
    menu: SettingsMenu,
    label: &'static str,
    icon: &'static str,
    active: bool,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let focus = shell.row_focus(format!("settings-menu-{label}"), cx);
    div()
        .id(gpui::SharedString::from(format!("settings-menu-{label}")))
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
                "enter" | "space" => this.set_settings_menu(menu, cx),
                "down" => window.focus_next(cx),
                "up" => window.focus_prev(cx),
                _ => {}
            }
        }))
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
            theme.muted_foreground
        })
        .hover(move |style| style.bg(theme.secondary).text_color(theme.foreground))
        .on_click(cx.listener(move |this, _, _, cx| this.set_settings_menu(menu, cx)))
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
        .when(active, |this| {
            this.child(
                Icon::empty()
                    .path(crate::ui::icon_path("check"))
                    .size(px(14.))
                    .text_color(theme.primary),
            )
        })
        .into_any_element()
}

/// 分区卡片：图标 + 标题 + 说明 + 内容。
fn section(
    icon: Option<&'static str>,
    title: &'static str,
    desc: &'static str,
    content: AnyElement,
    highlight: bool,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let mut heading = div().flex().items_center().gap(px(8.));
    if let Some(icon) = icon {
        heading = heading.child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(20.))
                .text_color(theme.muted_foreground),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(24.))
        .p(px(24.))
        .rounded(px(8.))
        .border_1()
        .border_color(if highlight {
            theme.primary
        } else {
            theme.border
        })
        .when(highlight, |this| {
            this.shadow(vec![
                gpui::BoxShadow::new(gpui::px(0.), gpui::px(0.), theme.primary.opacity(0.18))
                    .spread_radius(gpui::px(2.)),
            ])
        })
        .bg(theme.popover)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    heading.child(
                        div()
                            .text_size(px(16.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(title),
                    ),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(theme.muted_foreground)
                        .child(desc),
                ),
        )
        .child(content)
        .into_any_element()
}

fn theme_section(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let _ = lang;
    let mut cards = div().grid().grid_cols(3).gap(px(12.));
    for palette in PaletteId::ALL {
        cards = cards.child(theme_card(shell, palette, window, cx));
    }

    let accent_input = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(ColorPicker::new(shell.accent_picker()).large())
        .child(Input::new(shell.accent_input()).small().w(px(128.)))
        .child(if shell.accent_invalid() {
            div()
                .text_size(px(11.))
                .text_color(theme.danger)
                .child(i18n::t(lang, "settings.accent_invalid"))
                .into_any_element()
        } else {
            div()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "settings.accent_hint"))
                .into_any_element()
        });

    let mut theme_body = div().flex().flex_col().gap(px(12.)).child(cards);
    // 与 Tauri 一致：自定义 accent 仅在选择 Custom 调色板时显示，输入即生效。
    if shell.palette() == PaletteId::Custom {
        theme_body = theme_body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "settings.theme_custom")),
                )
                .child(accent_input),
        );
    }

    section(
        Some("palette"),
        i18n::t(lang, "settings.theme_title"),
        i18n::t(lang, "settings.theme_desc"),
        theme_body.into_any_element(),
        shell.settings_highlight(),
        cx,
    )
}

fn theme_card(
    shell: &QraftShell,
    palette: PaletteId,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let active = shell.palette() == palette;
    // 与 Tauri `ThemeCard` 同口径:左半强调色、右半背景色;System 用日夜背景,
    // Custom 用当前自定义 accent + 暗色背景。
    let (swatch_light, swatch_dark) = match palette {
        PaletteId::System => (
            theme::token(PaletteId::Daylight, "background").unwrap_or(theme.background),
            theme::token(PaletteId::Obsidian, "background").unwrap_or(theme.background),
        ),
        PaletteId::Custom => (
            crate::ui::shell::parse_accent_hex(&shell.user_config().theme.accent_color)
                .map_or(theme.primary, |value| gpui::Hsla::from(gpui::rgb(value))),
            theme::token(PaletteId::Obsidian, "background").unwrap_or(theme.background),
        ),
        _ => (
            theme::token(palette, "primary").unwrap_or(theme.primary),
            theme::token(palette, "background").unwrap_or(theme.background),
        ),
    };
    let name = palette_name(shell.lang(), palette);
    let focus = shell.row_focus(format!("theme-card-{}", palette.as_str()), cx);

    div()
        .id(gpui::SharedString::from(format!(
            "theme-card-{}",
            palette.as_str()
        )))
        .role(gpui::Role::Button)
        .aria_label(name)
        .aria_selected(active)
        .relative()
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 6.))
        })
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if interaction::handle_tab(event, window, cx) {
                return;
            }
            if interaction::is_activate_key(event) {
                this.set_palette(palette, window, cx);
            }
        }))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(6.))
        .bg(theme.popover)
        .border_color(if active { theme.primary } else { theme.border })
        .when(active, |this| {
            // Tauri 选中态:border-primary + ring-2 ring-primary/20
            this.border_1().shadow(vec![
                gpui::BoxShadow::new(gpui::px(0.), gpui::px(0.), theme.primary.opacity(0.2))
                    .spread_radius(gpui::px(2.)),
            ])
        })
        .when(!active, Styled::border_1)
        .hover(move |style| style.border_color(theme.primary))
        .active(move |style| style.bg(theme.list_active))
        .on_click(cx.listener(move |this, _, window, cx| this.set_palette(palette, window, cx)))
        .child(
            div()
                .flex()
                .h(px(48.))
                .rounded(px(4.))
                .overflow_hidden()
                .child(div().flex_1().h_full().bg(swatch_light))
                .child(div().flex_1().h_full().bg(swatch_dark)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(name),
                )
                .when(active, |this| {
                    this.child(
                        Icon::empty()
                            .path(crate::ui::icon_path("check"))
                            .size(px(14.))
                            .text_color(theme.primary),
                    )
                }),
        )
        .into_any_element()
}

fn palette_name(lang: Lang, palette: PaletteId) -> &'static str {
    match palette {
        PaletteId::System => i18n::t(lang, "settings.theme_system"),
        PaletteId::Obsidian => i18n::t(lang, "chrome.palette_name.obsidian"),
        PaletteId::DeepSea => i18n::t(lang, "chrome.palette_name.deep_sea"),
        PaletteId::Twilight => i18n::t(lang, "chrome.palette_name.twilight"),
        PaletteId::EmeraldNight => i18n::t(lang, "chrome.palette_name.emerald_night"),
        PaletteId::Daylight => i18n::t(lang, "chrome.palette_name.daylight"),
        PaletteId::Custom => i18n::t(lang, "settings.theme_custom"),
    }
}

#[allow(clippy::too_many_lines)]
fn font_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let count_text = i18n::t_with(
        lang,
        "settings.font_count",
        &[("count", &shell.fonts().len().to_string())],
    );
    let scale = shell.font_scale();
    let weight = shell.font_weight();

    let scale_options = [
        ("small", "settings.font_size_xs"),
        ("standard", "settings.font_size_standard"),
        ("large", "settings.font_size_l"),
        ("xlarge", "settings.font_size_xl"),
        ("xxlarge", "settings.font_size_xxl"),
    ];
    let weight_options = [
        ("light", "settings.font_weight_light"),
        ("regular", "settings.font_weight_regular"),
        ("medium", "settings.font_weight_medium"),
        ("semibold", "settings.font_weight_semibold"),
        ("bold", "settings.font_weight_bold"),
    ];

    let content = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        // 界面字体
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "settings.font_ui_label")),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(count_text),
                ),
        )
        .child(Select::new(shell.font_ui_select()).small().w_full())
        // 代码字体
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "settings.font_mono_label")),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "settings.font_mono_note")),
                ),
        )
        .child(Select::new(shell.font_mono_select()).small().w_full())
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "settings.font_mono_hint")),
        )
        // 字号
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(i18n::t(lang, "settings.font_size_label")),
        )
        .child(segmented(
            "font-scale",
            scale_options
                .iter()
                .map(|(value, key)| (*value, i18n::t(lang, key)))
                .collect(),
            None,
            scale,
            move |this: &mut QraftShell, value, cx| {
                this.set_fonts(None, None, Some(value.to_string()), None, cx);
            },
            cx,
        ))
        // 字重
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(i18n::t(lang, "settings.font_weight_label")),
        )
        .child(segmented(
            "font-weight",
            weight_options
                .iter()
                .map(|(value, key)| (*value, i18n::t(lang, key)))
                .collect(),
            Some(&[
                gpui::FontWeight::LIGHT,
                gpui::FontWeight::NORMAL,
                gpui::FontWeight::MEDIUM,
                gpui::FontWeight::SEMIBOLD,
                gpui::FontWeight::BOLD,
            ]),
            weight,
            move |this: &mut QraftShell, value, cx| {
                this.set_fonts(None, None, None, Some(value.to_string()), cx);
            },
            cx,
        ))
        // 预览：UI 字体与代码字体各自独立卡片（Tauri SettingsPanel 同构）。
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted.opacity(0.3))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "settings.font_preview_ui")),
                )
                .child(
                    div()
                        .text_size(px(18.))
                        .text_color(theme.foreground)
                        .child("The quick brown fox jumps over the lazy dog"),
                )
                .child(
                    div()
                        .text_size(px(18.))
                        .text_color(theme.foreground)
                        .child("敏捷的棕色狐狸跳过了懒狗的背"),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(theme.muted_foreground)
                        .child("0123456789 ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted.opacity(0.3))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "settings.font_preview_mono")),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.foreground)
                        .child("SELECT * FROM users WHERE id = 42;"),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.foreground)
                        .child("const greet = (name: string) => `Hello, ${name}!`;"),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.muted_foreground)
                        .child("0123456789 abcdefghijklmnopqrstuvwxyz"),
                ),
        )
        .into_any_element();

    section(
        Some("type"),
        i18n::t(lang, "settings.font_title"),
        i18n::t(lang, "settings.font_desc"),
        content,
        shell.settings_highlight(),
        cx,
    )
}

fn general_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();

    let content = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(field_label(i18n::t(lang, "settings.max_history"), theme))
        .child(Input::new(shell.max_history_input()).w_full())
        .children(shell.settings_error().map(|error| {
            div()
                .text_size(px(12.))
                .text_color(theme.danger)
                .child(error.to_string())
        }))
        .child(
            div().flex().items_center().gap(px(8.)).child(
                Checkbox::new("settings-confirm-clear")
                    .label(i18n::t(lang, "settings.confirm_clear"))
                    .checked(shell.confirm_on_clear())
                    .on_click(cx.listener(|this, checked: &bool, window, cx| {
                        if *checked != this.confirm_on_clear() {
                            QraftShell::toggle_confirm_on_clear(this, window, cx);
                        }
                    })),
            ),
        )
        .child(field_label(i18n::t(lang, "settings.language_label"), theme))
        .child(Select::new(shell.language_select()).w_full())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(theme.foreground)
                                .child(i18n::t(lang, "settings.smart_detect")),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(i18n::t(lang, "settings.smart_detect_hint")),
                        ),
                )
                .child(
                    Switch::new("settings-smart-detect")
                        .checked(shell.is_smart_detection_enabled())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_smart_detection(window, cx);
                        })),
                ),
        )
        .into_any_element();

    let footer = div()
        .flex()
        .gap(px(8.))
        .child(
            Button::new("settings-general-save")
                .primary()
                .label(i18n::t(lang, "settings.save"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.save_general(window, cx);
                })),
        )
        .child(
            Button::new("settings-general-reset")
                .outline()
                .label(i18n::t(lang, "settings.reset"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.reset_general(window, cx);
                })),
        )
        .into_any_element();

    section_with_footer(
        None,
        i18n::t(lang, "settings.general_title"),
        i18n::t(lang, "settings.general_desc"),
        content,
        footer,
        shell.settings_highlight(),
        cx,
    )
}

fn tools_section(shell: &QraftShell, _window: &mut Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let tab = shell.settings_tools_tab();

    // 与 Tauri `TabsList` 同形:muted 容器 + 选中项白底阴影,不是两个独立描边按钮。
    let tabs = div()
        .flex()
        .items_center()
        .gap(px(2.))
        .h(px(36.))
        .p(px(3.))
        .rounded(px(10.))
        .bg(theme.muted)
        .child(tools_tab_button(
            ToolsTab::Editor,
            i18n::t(lang, "settings.editor_title"),
            "file-code",
            tab,
            cx,
        ))
        .child(tools_tab_button(
            ToolsTab::Json,
            i18n::t(lang, "settings.tools_tab_json_formatter"),
            "braces",
            tab,
            cx,
        ));

    let body = match tab {
        ToolsTab::Editor => editor_tools(shell, cx),
        ToolsTab::Json => json_tools(shell, cx),
    };

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(div().flex().child(tabs))
        .child(body)
        .into_any_element()
}

fn tools_tab_button(
    tab: ToolsTab,
    label: &'static str,
    icon: &'static str,
    active: ToolsTab,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let selected = tab == active;
    div()
        .id(gpui::SharedString::from(format!("tools-tab-{label}")))
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(30.))
        .px(px(12.))
        .rounded(px(7.))
        .text_size(px(14.))
        .text_color(if selected {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .when(selected, |this| {
            this.bg(theme.background).shadow(vec![
                gpui::BoxShadow::new(gpui::px(0.), gpui::px(1.), gpui::black().opacity(0.08))
                    .blur_radius(gpui::px(2.)),
            ])
        })
        .when(!selected, |this| {
            this.hover(move |style| style.text_color(theme.foreground))
        })
        .on_click(cx.listener(move |this, _, _, cx| this.set_settings_tools_tab(tab, cx)))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(16.))
                .text_color(if selected {
                    theme.primary
                } else {
                    theme.muted_foreground
                }),
        )
        .child(label)
        .into_any_element()
}

#[allow(clippy::too_many_lines, clippy::let_and_return)]
fn editor_tools(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let display = &shell.user_config().editor.display;

    let mut rows = div().flex().flex_col().gap(px(8.));
    // GPUI 文本编辑器已接入自动换行与缩进参考线；括号着色 / 吸顶滚动 /
    // Minimap 尚未接入渲染层，开关保持禁用并标注「暂未生效」，避免假开关。
    let toggles: [(&'static str, &'static str, bool, bool); 5] = [
        (
            "bracketPairColorization",
            "settings.editor_bracketPairColorization",
            display.bracket_pair_colorization,
            false,
        ),
        (
            "stickyScroll",
            "settings.editor_stickyScroll",
            display.sticky_scroll,
            false,
        ),
        (
            "indentationGuides",
            "settings.editor_indentationGuides",
            display.indentation_guides,
            true,
        ),
        (
            "wordWrap",
            "settings.editor_wordWrap",
            display.word_wrap,
            true,
        ),
        ("minimap", "settings.editor_minimap", display.minimap, false),
    ];
    for (key, label_key, checked, supported) in toggles {
        let hint_key = format!("{label_key}_hint");
        let hint = i18n::t(shell.lang(), &hint_key);
        let hint = if supported {
            hint.to_string()
        } else {
            format!(
                "{}（{}）",
                hint,
                i18n::t(shell.lang(), "settings.pending_badge")
            )
        };
        rows = rows.child(switch_row(
            "editor-display",
            i18n::t(shell.lang(), label_key),
            hint,
            checked,
            supported,
            move |this, window, cx| {
                let value = !checked;
                this.set_editor_display(key, serde_json::Value::Bool(value), window, cx);
            },
            cx,
        ));
    }
    // 字号 / 缩进宽度 / 缩进字符与开关行同构:说明在左、控件右对齐。
    rows = rows
        .child(select_row(
            "editor-font-size",
            i18n::t(lang, "settings.editor_fontSize"),
            i18n::t(lang, "settings.editor_fontSize_hint"),
            shell.editor_font_size_select(),
            cx,
        ))
        .child(select_row(
            "editor-tab-size",
            i18n::t(lang, "settings.editor_tabSize"),
            i18n::t(lang, "settings.editor_tabSize_hint"),
            shell.editor_tab_size_select(),
            cx,
        ))
        .child(select_row(
            "editor-insert-spaces",
            i18n::t(lang, "settings.editor_insertSpaces"),
            i18n::t(lang, "settings.editor_insertSpaces_hint"),
            shell.editor_insert_spaces_select(),
            cx,
        ));

    let content = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(field_label(
            i18n::t(lang, "settings.editor_display_label"),
            theme,
        ))
        .child(rows)
        .into_any_element();

    div()
        .flex()
        .flex_col()
        .gap(px(24.))
        .child(section(
            Some("file-code"),
            i18n::t(lang, "settings.editor_title"),
            i18n::t(lang, "settings.editor_desc"),
            content,
            shell.settings_highlight(),
            cx,
        ))
        .child(naming_section(shell, cx))
        .into_any_element()
}

/// 「命名风格」卡：启用项 + 循环顺序（对齐 Tauri 设置卡）。
#[allow(clippy::too_many_lines)]
fn naming_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let enabled = shell.naming_enabled();
    let order = shell.naming_order();

    let mut styles = div().grid().grid_cols(2).gap(px(12.));
    for id in naming::CONVENTIONS {
        let checked = enabled.iter().any(|value| value == id);
        styles = styles.child(
            Checkbox::new(id)
                .label(id)
                .checked(checked)
                .on_click(cx.listener(move |this, _checked: &bool, window, cx| {
                    this.toggle_naming_enabled(id, window, cx);
                })),
        );
    }

    // 循环顺序：单一描边容器 + 行间分隔线（Tauri `divide-y`），不是每行一张卡。
    let mut order_rows = div()
        .flex()
        .flex_col()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background);
    let total = order.len();
    for (index, id) in order.iter().enumerate() {
        let label = id.clone();
        let up_label = i18n::t_with(lang, "settings.move_up_aria", &[("label", &label)]);
        let down_label = i18n::t_with(lang, "settings.move_down_aria", &[("label", &label)]);
        order_rows = order_rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .px(px(12.))
                .py(px(8.))
                .when(index > 0, |this| {
                    this.border_t_1().border_color(theme.border)
                })
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(theme.foreground)
                        .child(label),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(
                            Button::new(gpui::SharedString::from(format!("naming-up-{id}")))
                                .ghost()
                                .small()
                                .label("↑")
                                .tooltip(up_label)
                                .disabled(index == 0)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.move_naming_order(index, -1, window, cx);
                                })),
                        )
                        .child(
                            Button::new(gpui::SharedString::from(format!("naming-down-{id}")))
                                .ghost()
                                .small()
                                .label("↓")
                                .tooltip(down_label)
                                .disabled(index + 1 >= total)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.move_naming_order(index, 1, window, cx);
                                })),
                        ),
                ),
        );
    }

    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(field_label(
            i18n::t(lang, "settings.editor_enabled_label"),
            theme,
        ))
        .child(styles)
        .child(field_label(
            i18n::t(lang, "settings.editor_order_label"),
            theme,
        ))
        .child(order_rows)
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "settings.editor_cycle_hint")),
        )
        .into_any_element();

    section(
        Some("case-sensitive"),
        i18n::t(lang, "settings.editor_naming_title"),
        i18n::t(lang, "settings.editor_naming_desc"),
        content,
        false,
        cx,
    )
}

fn json_tools(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();

    let content = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(field_label(i18n::t(lang, "settings.json_indent"), theme))
        .child(Input::new(shell.json_indent_input()).small().w(px(120.)))
        .children(shell.settings_error().map(|error| {
            div()
                .text_size(px(12.))
                .text_color(theme.danger)
                .child(error.to_string())
        }))
        .child(switch_row(
            "json-use-tabs",
            i18n::t(lang, "settings.json_use_tabs"),
            i18n::t(lang, "settings.json_use_tabs_hint"),
            shell.json_use_tabs(),
            true,
            |this, _window, cx| this.toggle_json_use_tabs(cx),
            cx,
        ))
        .into_any_element();

    let footer = div()
        .flex()
        .gap(px(8.))
        .child(
            Button::new("settings-json-save")
                .primary()
                .label(i18n::t(lang, "settings.save"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.save_json_prefs(window, cx);
                })),
        )
        .child(
            Button::new("settings-json-reset")
                .outline()
                .label(i18n::t(lang, "settings.reset"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.json_indent_input().update(cx, |state, cx| {
                        state.set_value("2", window, cx);
                    });
                    if this.json_use_tabs() {
                        this.toggle_json_use_tabs(cx);
                    }
                })),
        )
        .into_any_element();

    section_with_footer(
        Some("braces"),
        i18n::t(lang, "settings.tools_tab_json_formatter"),
        i18n::t(lang, "settings.json_formatter_desc"),
        content,
        footer,
        shell.settings_highlight(),
        cx,
    )
}

#[allow(clippy::too_many_lines)]
fn shortcuts_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();

    let mut grid = div().grid().grid_cols(2).gap(px(16.));
    for (key, label_key) in QraftShell::SHORTCUT_FIELDS {
        let value = shell.shortcut_edit_value(key).to_string();
        let has_value = !value.is_empty();
        let capturing = shell.capturing_shortcut() == Some(key);
        let mut label_row = div().flex().items_center().gap(px(4.)).child(
            div()
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(i18n::t(lang, label_key)),
        );
        // 与 Tauri 一致:搜索快捷键暂未接线,标签旁给出「暂未生效」徽标。
        if key == "search" {
            label_row = label_row.child(
                div()
                    .px(px(4.))
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(theme.muted)
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "settings.pending_badge")),
            );
        }

        let item = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(label_row)
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("shortcut-{key}")))
                            .w_full()
                            .h(px(36.))
                            .flex()
                            .items_center()
                            .px(px(12.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(if capturing {
                                theme.primary
                            } else {
                                theme.border
                            })
                            .when(capturing, |this| {
                                this.shadow(vec![
                                    gpui::BoxShadow::new(px(0.), px(0.), theme.ring.opacity(0.5))
                                        .spread_radius(px(2.)),
                                ])
                            })
                            .bg(theme.background)
                            .text_size(px(14.))
                            .text_color(if capturing {
                                theme.muted_foreground
                            } else if has_value {
                                theme.foreground
                            } else {
                                theme.muted_foreground
                            })
                            .when(!capturing && has_value, |this| {
                                this.font_family(theme.mono_font_family.clone())
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.begin_shortcut_capture(key, cx);
                            }))
                            .child(if capturing {
                                i18n::t(lang, "settings.shortcut_capture").to_string()
                            } else if has_value {
                                value
                            } else {
                                i18n::t(lang, "settings.shortcut_none").to_string()
                            }),
                    )
                    .when(!capturing && has_value, |this| {
                        this.child(
                            div()
                                .id(gpui::SharedString::from(format!("shortcut-clear-{key}")))
                                .absolute()
                                .right(px(4.))
                                .top(px(4.))
                                .size(px(28.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(4.))
                                .hover(move |style| style.bg(theme.secondary))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_shortcut(key, String::new(), window, cx);
                                }))
                                .child(
                                    Icon::empty()
                                        .path(crate::ui::icon_path("x"))
                                        .size(px(16.))
                                        .text_color(theme.muted_foreground),
                                ),
                        )
                    }),
            );
        grid = grid.child(item);
    }

    let footer = div()
        .flex()
        .gap(px(8.))
        .child(
            Button::new("settings-shortcuts-save")
                .primary()
                .label(i18n::t(lang, "settings.save_shortcuts"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.save_shortcuts(window, cx);
                })),
        )
        .child(
            Button::new("settings-shortcuts-reset")
                .outline()
                .label(i18n::t(lang, "settings.restore_defaults"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.reset_shortcuts(window, cx);
                })),
        )
        .into_any_element();

    section_with_footer(
        None,
        i18n::t(lang, "settings.shortcut_title"),
        i18n::t(lang, "settings.shortcut_desc"),
        grid.into_any_element(),
        footer,
        shell.settings_highlight(),
        cx,
    )
}

fn field_label(label: &'static str, theme: &gpui::component::Theme) -> AnyElement {
    div()
        .text_size(px(12.))
        .text_color(theme.foreground)
        .child(label)
        .into_any_element()
}

fn switch_row(
    id: &'static str,
    label: &'static str,
    hint: impl Into<gpui::SharedString>,
    checked: bool,
    enabled: bool,
    toggle: impl Fn(&mut QraftShell, &mut Window, &mut Context<QraftShell>) + 'static,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let hint: gpui::SharedString = hint.into();
    let mut text = div().flex().flex_col().gap(px(2.)).child(
        div()
            .text_size(px(14.))
            .text_color(theme.foreground)
            .child(label),
    );
    if !hint.is_empty() {
        text = text.child(
            div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(hint),
        );
    }

    let mut switch = Switch::new(id).checked(checked);
    if enabled {
        switch = switch.on_click(cx.listener(move |this, _, window, cx| toggle(this, window, cx)));
    } else {
        switch = switch.disabled(true);
    }

    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(12.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .child(text)
        .child(switch)
        .into_any_element()
}

/// 与开关行同构的下拉行：说明在左、控件右对齐（Tauri 设置页字号/缩进行）。
fn select_row(
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    select: &gpui::Entity<
        gpui::component::select::SelectState<
            gpui::component::searchable_list::SearchableVec<String>,
        >,
    >,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(gpui::SharedString::from(format!(
            "settings-select-row-{id}"
        )))
        .test_support()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .id(gpui::SharedString::from(format!(
                    "settings-select-row-label-{id}"
                )))
                .test_support()
                .flex()
                .flex_1()
                .flex_col()
                .gap(px(2.))
                .min_w_0()
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(theme.foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(hint),
                ),
        )
        .child(
            div()
                .id(gpui::SharedString::from(format!(
                    "settings-select-row-control-{id}"
                )))
                .test_support()
                .w(px(96.))
                .flex_shrink_0()
                .child(Select::new(select).w_full()),
        )
        .into_any_element()
}

/// 分区卡片 + 卡片外动作行（Tauri 表单的 Save/Reset 位于 Card 之外）。
fn section_with_footer(
    icon: Option<&'static str>,
    title: &'static str,
    desc: &'static str,
    content: AnyElement,
    footer: AnyElement,
    highlight: bool,
    cx: &Context<QraftShell>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(24.))
        .child(section(icon, title, desc, content, highlight, cx))
        .child(footer)
        .into_any_element()
}

/// 字号 / 字重档位按钮组（Tauri `SettingsPanel` 的五个等宽描边按钮）。
///
/// `weights` 给字重组按档位预览各自字重；字号组传 `None`，选中项用 medium。
fn segmented(
    id: &'static str,
    options: Vec<(&'static str, &'static str)>,
    weights: Option<&[gpui::FontWeight]>,
    active: &str,
    on_select: impl Fn(&mut QraftShell, &'static str, &mut Context<QraftShell>) + 'static,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let on_select = std::rc::Rc::new(on_select);
    let mut row = div()
        .id(gpui::SharedString::from(format!("segmented-{id}")))
        .flex()
        .gap(px(8.));
    for (index, (value, label)) in options.into_iter().enumerate() {
        let selected = value == active;
        let on_select = on_select.clone();
        let weight = match weights {
            Some(weights) => weights
                .get(index)
                .copied()
                .unwrap_or(gpui::FontWeight::NORMAL),
            None if selected => gpui::FontWeight::MEDIUM,
            None => gpui::FontWeight::NORMAL,
        };
        row = row.child(
            div()
                .id(gpui::SharedString::from(format!("segmented-{id}-{value}")))
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(6.))
                .border_1()
                .border_color(if selected { theme.primary } else { theme.input })
                .when(selected, |this| this.bg(theme.primary.opacity(0.05)))
                .text_size(px(14.))
                .font_weight(weight)
                .text_color(if selected {
                    theme.primary
                } else {
                    theme.muted_foreground
                })
                .hover(move |style| style.bg(theme.secondary.opacity(0.5)))
                .on_click(cx.listener(move |this, _, _, cx| on_select(this, value, cx)))
                .child(label),
        );
    }
    row.into_any_element()
}
