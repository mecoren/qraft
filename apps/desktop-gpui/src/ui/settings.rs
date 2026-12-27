//! 设置面板（Ctrl+,）：880×620 模态，左侧菜单 + 右侧分区内容。
//!
//! 结构对齐 Tauri `SettingsDialog.tsx` / `SettingsPanel.tsx`，按 Linear 设计语言收口：
//! 主题（跟随系统 / 亮色 / 暗色 + 自定义 accent 色；旧调色板仅作持久化兼容）、字体
//! （界面/代码字体族 + 固定类型尺度预览）、通用（最大历史数、清空前确认、语言、
//! 剪贴板智能检测）、工具设置（编辑器展示 / 命名风格 / JSON 缩进）、快捷键（27 项可录制）。
//!
//! 数据契约：通用 / 编辑器 / 快捷键写入 `config.json`（与 Tauri 共用）；
//! 兼容旧主题值与字体族写入 `prefs.json`（Tauri 侧对应 localStorage）。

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
        // 录制态临时挂载上下文：Tab / Shift+Tab 作为待录入快捷键处理，
        // 否则会被 gpui-base Root 的焦点切换绑定消费。
        .when(shell.capturing_shortcut().is_some(), |this| {
            this.key_context(crate::state::actions::SHORTCUT_CAPTURE_CONTEXT)
        })
        .on_action(cx.listener(
            |this: &mut QraftShell, _: &crate::state::actions::CaptureShortcutTab, window, cx| {
                if let Some(field) = this.capturing_shortcut() {
                    this.set_shortcut(field, "Tab".to_string(), window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut QraftShell,
             _: &crate::state::actions::CaptureShortcutTabPrev,
             window,
             cx| {
                if let Some(field) = this.capturing_shortcut() {
                    this.set_shortcut(field, "Shift+Tab".to_string(), window, cx);
                }
            },
        ))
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
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.capturing_shortcut().is_some() {
                    this.cancel_shortcut_capture(cx);
                }
                cx.stop_propagation();
            }),
        )
        .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            // 录制快捷键时优先在捕获阶段处理：Esc 只取消录制（不关闭设置面板，
            // 保留未保存的快捷键草稿），Tab 可作为普通按键录入而不移动焦点。
            if let Some(field) = this.capturing_shortcut() {
                cx.stop_propagation();
                let key = event.keystroke.key.as_str();
                if key == "escape" {
                    this.cancel_shortcut_capture(cx);
                } else if matches!(key, "backspace" | "delete")
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.alt
                    && !event.keystroke.modifiers.shift
                    && !event.keystroke.modifiers.platform
                {
                    this.set_shortcut(field, String::new(), window, cx);
                } else if let Some(combo) = crate::ui::shell::combo_from_keystroke(&event.keystroke)
                {
                    this.set_shortcut(field, combo, window, cx);
                }
                return;
            }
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
                .cursor(CursorStyle::OpenHand)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(
                        |this: &mut QraftShell, event: &gpui::MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            if this.capturing_shortcut().is_some() {
                                this.cancel_shortcut_capture(cx);
                            }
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
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .text_size(gpui::rems(14.0 / 15.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(i18n::t(lang, "settings.title")),
                                )
                                .child(
                                    div()
                                        .text_size(gpui::rems(11.0 / 15.0))
                                        .text_color(theme.muted_foreground)
                                        .child(if matches!(lang, Lang::EnUs) {
                                            "Changes apply instantly and persist automatically"
                                        } else {
                                            "改动即时生效并自动保存"
                                        }),
                                ),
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
                                    .rounded(px(6.))
                                    .bg(theme.primary.opacity(0.12))
                                    .text_size(gpui::rems(11.0 / 15.0))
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
                        .size(px(28.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .text_color(theme.muted_foreground)
                        .aria_label(i18n::t(lang, "chrome.settings_dialog.close_aria"))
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
        .h(px(32.))
        .px(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .text_size(gpui::rems(14.0 / 15.0))
        .when(active, |this| {
            this.bg(theme::token_for(theme.background, "selected").unwrap_or(theme.secondary))
                .text_color(theme.foreground)
                .font_weight(gpui::FontWeight::MEDIUM)
        })
        .text_color(if active {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .hover(move |style| style.bg(theme.accent).text_color(theme.foreground))
        .on_click(cx.listener(move |this, _, _, cx| this.set_settings_menu(menu, cx)))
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
        .gap(px(22.))
        .p(px(22.))
        .rounded(px(12.))
        .border_1()
        .border_color(if highlight {
            theme.primary
        } else {
            theme.border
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
                            .text_size(gpui::rems(1.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(title),
                    ),
                )
                .child(
                    div()
                        .text_size(gpui::rems(13.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(desc),
                ),
        )
        .child(content)
        .into_any_element()
}

fn hex_label(color: gpui::Hsla) -> String {
    let rgba = gpui::Rgba::from(color);
    format!(
        "#{:02X}{:02X}{:02X}",
        crate::ui::shell::channel_byte(rgba.r),
        crate::ui::shell::channel_byte(rgba.g),
        crate::ui::shell::channel_byte(rgba.b)
    )
}

#[allow(clippy::too_many_lines)]
fn theme_section(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let is_en = matches!(lang, Lang::EnUs);
    let ink_3 = theme::token_for(theme.background, "ink-3").unwrap_or(theme.muted_foreground);

    // Linear 外观模式：跟随系统 / 亮色 / 暗色 / 自定义 accent，互斥四态用分段控件表达。
    let current = match shell.palette() {
        PaletteId::System => "system",
        PaletteId::Daylight => "light",
        PaletteId::Custom => "custom",
        _ => "dark",
    };
    let modes = [
        (
            "system",
            i18n::t(lang, "chrome.theme_mode.system"),
            PaletteId::System,
        ),
        (
            "light",
            i18n::t(lang, "chrome.theme_mode.light"),
            PaletteId::Daylight,
        ),
        (
            "dark",
            i18n::t(lang, "chrome.theme_mode.dark"),
            PaletteId::Obsidian,
        ),
        (
            "custom",
            i18n::t(lang, "settings.theme_custom"),
            PaletteId::Custom,
        ),
    ];
    let mut mode_row = div()
        .id("segmented-theme-mode")
        .flex()
        .items_center()
        .gap(px(2.))
        .h(px(32.))
        .p(px(2.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary);
    for (value, label, palette) in modes {
        let active = value == current;
        mode_row = mode_row.child(
            div()
                .id(gpui::SharedString::from(format!("theme-mode-{value}")))
                .test_support()
                .role(gpui::Role::Button)
                .aria_label(label)
                .aria_selected(active)
                .flex()
                .items_center()
                .justify_center()
                .h(px(26.))
                .px(px(12.))
                .rounded(px(6.))
                .text_size(gpui::rems(13.0 / 15.0))
                .font_weight(if active {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .when(active, |this| this.bg(theme.popover))
                .when(!active, |this| {
                    this.hover(move |style| style.text_color(theme.foreground))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_palette(palette, window, cx);
                }))
                .child(label),
        );
    }

    let hint = if is_en {
        if theme.background.l > 0.5 {
            "Light — paper canvas, 7% ink hairlines, indigo reserved for the primary action"
        } else {
            "Dark — warm-black canvas, 7% white hairlines, indigo reserved for the primary action"
        }
    } else if theme.background.l > 0.5 {
        "亮色——纸白画布、7% 墨色发丝线、indigo 只给主操作"
    } else {
        "暗色——暖黑画布、7% 白发丝线、indigo 只给主操作"
    };

    let tokens: [(&str, gpui::Hsla); 11] = [
        ("画布 Canvas", theme.background),
        ("表面 Surface 1", theme.popover),
        ("抬升 Surface 2", theme.secondary),
        ("主文本 Ink", theme.foreground),
        ("次文本 Ink 2", theme.muted_foreground),
        ("弱文本 Ink 3", ink_3),
        ("强调 Accent", theme.primary),
        ("强调文本 Accent Ink", theme.info),
        ("紧急 Urgent", theme.danger),
        ("警告 Warn", theme.warning),
        ("正常 Ok", theme.success),
    ];
    let mut swatches = div().flex().flex_wrap().gap_x(px(14.)).gap_y(px(8.));
    for (name, color) in tokens {
        swatches = swatches.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(24.))
                .child(
                    div()
                        .size(px(16.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(color),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(name),
                )
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(ink_3)
                        .child(hex_label(color)),
                ),
        );
    }

    // 7 套预设：System / Light / Dark / Custom 由上方外观模式覆盖，这里补齐
    // 4 个带色相的深色预设与 Daylight 预设（与 Tauri 色板矩阵同源）。
    let preset_items = [
        (PaletteId::Obsidian, "chrome.palette_name.obsidian"),
        (PaletteId::DeepSea, "chrome.palette_name.deep_sea"),
        (PaletteId::Twilight, "chrome.palette_name.twilight"),
        (PaletteId::EmeraldNight, "chrome.palette_name.emerald_night"),
        (PaletteId::Daylight, "chrome.palette_name.daylight"),
    ];
    let mut preset_grid = div()
        .id("theme-preset-grid")
        .test_support()
        .flex()
        .flex_wrap()
        .gap(px(8.));
    for (palette, label_key) in preset_items {
        let active = shell.palette() == palette;
        let swatch = theme::token(palette, "background").unwrap_or(theme.background);
        let accent = theme::token(palette, "primary").unwrap_or(theme.primary);
        let label = i18n::t(lang, label_key);
        let preset_id = format!("settings-theme-preset-{}", palette.as_str());
        let focus = shell.row_focus(preset_id.clone(), cx);
        preset_grid = preset_grid.child(
            div()
                .id(gpui::SharedString::from(format!(
                    "theme-preset-{}",
                    palette.as_str()
                )))
                .accessibility_id(gpui::SharedString::from(preset_id))
                .test_support()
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
                            .rounded(gpui::px(10.))
                            .border_2()
                            .border_color(theme.primary),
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
                        "enter" | "space" => this.set_palette(palette, window, cx),
                        "right" | "down" => window.focus_next(cx),
                        "left" | "up" => window.focus_prev(cx),
                        _ => {}
                    }
                }))
                .flex()
                .items_center()
                .gap(px(7.))
                .h(px(30.))
                .px(px(9.))
                .rounded(px(8.))
                .border_1()
                .border_color(if active { theme.primary } else { theme.border })
                .when(active, |this| this.bg(theme.popover))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .hover(move |style| style.border_color(theme.primary))
                .child(
                    div()
                        .size(px(14.))
                        .flex_shrink_0()
                        .rounded(px(7.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(swatch)
                        .child(
                            div()
                                .absolute()
                                .right(px(2.))
                                .top(px(2.))
                                .size(px(5.))
                                .rounded(px(3.))
                                .bg(accent),
                        ),
                )
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_palette(palette, window, cx);
                })),
        );
    }
    let preset_panel = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(gpui::rems(13.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(if is_en {
                    "Preset themes"
                } else {
                    "预设主题"
                }),
        )
        .child(preset_grid);

    let custom_panel = (shell.palette() == PaletteId::Custom).then(|| {
        let feedback = if shell.accent_invalid() {
            div()
                .id("theme-accent-invalid")
                .role(gpui::Role::Alert)
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.danger)
                .child(i18n::t(lang, "settings.accent_invalid"))
                .into_any_element()
        } else {
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "settings.accent_hint"))
                .into_any_element()
        };
        div()
            .id("theme-custom-panel")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.secondary)
            .child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "settings.theme_custom")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        ColorPicker::new(shell.accent_picker())
                            .small()
                            .anchor(gpui::Anchor::TopLeft)
                            .accessibility_label(i18n::t(lang, "settings.accent_picker_aria")),
                    )
                    .child(
                        Input::new(shell.accent_input())
                            .small()
                            .w(px(132.))
                            .aria_label(i18n::t(lang, "settings.accent_hex_aria")),
                    )
                    .child(feedback),
            )
            .into_any_element()
    });

    let body = div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .min_w(px(0.))
                        .text_size(gpui::rems(13.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(if is_en { "Appearance" } else { "外观模式" }),
                )
                .child(mode_row),
        )
        .child(
            div()
                .text_size(gpui::rems(13.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(hint),
        )
        .children(custom_panel)
        .child(preset_panel)
        .child(swatches)
        .into_any_element();

    section(
        Some("palette"),
        i18n::t(lang, "settings.theme_title"),
        if is_en {
            "Color system with system / light / dark appearance and custom accent"
        } else {
            "色彩系统，跟随系统 / 亮色 / 暗色外观与自定义强调色"
        },
        body,
        shell.settings_highlight(),
        cx,
    )
}

/// 字号 / 字重档位分段控件（Linear 分段样式；点击即写入 prefs 并热更新）。
fn font_segmented(
    lang: Lang,
    title: &'static str,
    current: &str,
    options: &[(&'static str, &'static str)],
    is_weight: bool,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let mut group = div()
        .id(gpui::SharedString::from(format!("font-group-{is_weight}")))
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .aria_label(i18n::t(lang, title))
        .accessibility_id(gpui::SharedString::from(format!(
            "settings-font-group-{is_weight}"
        )));
    for (value, key) in options {
        let active = current == *value;
        let value = *value;
        group = group.child(
            div()
                .id(gpui::SharedString::from(format!(
                    "font-opt-{is_weight}-{value}"
                )))
                .accessibility_id(gpui::SharedString::from(format!(
                    "settings-font-{is_weight}-{value}"
                )))
                .flex()
                .items_center()
                .justify_center()
                .h(px(26.))
                .px(px(12.))
                .rounded(px(6.))
                .when(active, |this| this.bg(theme.popover))
                .text_size(gpui::rems(12.0 / 15.0))
                .font_weight(if active {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .when(!active, |this| {
                    this.hover(move |style| style.text_color(theme.foreground))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if is_weight {
                        this.set_fonts(None, None, None, Some(value.to_string()), cx);
                    } else {
                        this.set_fonts(None, None, Some(value.to_string()), None, cx);
                    }
                }))
                .child(i18n::t(lang, key)),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(gpui::rems(13.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, title)),
        )
        .child(group)
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn font_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let is_en = matches!(lang, Lang::EnUs);
    let ink_3 = theme::token_for(theme.background, "ink-3").unwrap_or(theme.muted_foreground);
    let count_text = i18n::t_with(
        lang,
        "settings.font_count",
        &[("count", &shell.fonts().len().to_string())],
    );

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
                        .text_size(gpui::rems(13.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "settings.font_ui_label")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(ink_3)
                        .child(count_text),
                ),
        )
        .child(Select::new(shell.font_ui_select()).small().w_full().accessibility_label(i18n::t(lang, "settings.font_ui_label")).accessibility_id("settings-font-ui"))
        // 代码字体
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(gpui::rems(13.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "settings.font_mono_label")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(ink_3)
                        .child(i18n::t(lang, "settings.font_mono_note")),
                ),
        )
        .child(Select::new(shell.font_mono_select()).small().w_full().accessibility_label(i18n::t(lang, "settings.font_mono_label")).accessibility_id("settings-font-mono"))
        .child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "settings.font_mono_hint")),
        )
        // 字号档位（Tauri 同款 5 档）
        .child(font_segmented(
            lang,
            "settings.font_size_label",
            shell.font_scale(),
            &[
                ("small", "settings.font_size_xs"),
                ("standard", "settings.font_size_standard"),
                ("large", "settings.font_size_l"),
                ("xlarge", "settings.font_size_xl"),
                ("xxlarge", "settings.font_size_xxl"),
            ],
            false,
            cx,
        ))
        // 字重档位（Tauri 同款 5 档）
        .child(font_segmented(
            lang,
            "settings.font_weight_label",
            shell.font_weight(),
            &[
                ("light", "settings.font_weight_light"),
                ("regular", "settings.font_weight_regular"),
                ("medium", "settings.font_weight_medium"),
                ("semibold", "settings.font_weight_semibold"),
                ("bold", "settings.font_weight_bold"),
            ],
            true,
            cx,
        ))
        // 类型尺度预览：字族 / 字号 / 字重 / 行高。
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(16.))
                .rounded(px(12.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(ink_3)
                        .child(if is_en { "Preview" } else { "预览" }),
                )
                .child(
                    div()
                        .text_size(gpui::rems(26.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(if is_en {
                            "Page title 26 Medium"
                        } else {
                            "页标题 26 Medium"
                        }),
                )
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(if is_en {
                            "Title 15 Semibold"
                        } else {
                            "标题 15 Semibold"
                        }),
                )
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .line_height(px(20.))
                        .text_color(theme.muted_foreground)
                        .child(if is_en {
                            "Body 15 Regular · line height +5: encoding, formatting, generators and image work all run on this machine."
                        } else {
                            "正文 15 Regular · 行距 +5：编码、格式化、生成与图像处理都在本机完成。"
                        }),
                )
                .child(
                    div()
                        .text_size(gpui::rems(13.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(ink_3)
                        .child(if is_en {
                            "Meta 13 Medium"
                        } else {
                            "元信息 13 Medium"
                        }),
                )
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(ink_3)
                        .child("QRAFT-05"),
                ),
        )
        .into_any_element();

    section(
        Some("type"),
        i18n::t(lang, "settings.font_title"),
        if is_en {
            "Families, size and weight are selectable; line heights follow the fixed type scale"
        } else {
            "字族、字号与字重可换；行高遵循固定类型尺度"
        },
        content,
        shell.settings_highlight(),
        cx,
    )
}

#[allow(clippy::too_many_lines)]
fn general_section(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let is_en = matches!(lang, Lang::EnUs);

    let content = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(field_label(i18n::t(lang, "settings.max_history"), theme))
        .child(
            Input::new(shell.max_history_input())
                .w_full()
                .aria_label(i18n::t(lang, "settings.max_history")),
        )
        .children(shell.settings_error().map(|error| {
            div()
                .text_size(gpui::rems(12.0 / 15.0))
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
        .child(
            Select::new(shell.language_select())
                .w_full()
                .accessibility_label(i18n::t(lang, "settings.language_label")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.foreground)
                                .child(i18n::t(lang, "settings.smart_detect")),
                        )
                        .child(
                            div()
                                .text_size(gpui::rems(11.0 / 15.0))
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
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.foreground)
                                .child(if is_en {
                                    "Import from Rune"
                                } else {
                                    "从 Rune 导入偏好"
                                }),
                        )
                        .child(
                            div()
                                .text_size(gpui::rems(11.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(if is_en {
                                    "Reads Rune's prefs.json once (theme, language, fonts, favorites, recents, shortcuts, editor display) without modifying it."
                                } else {
                                    "只读导入 Rune 的 prefs.json（主题、语言、字体、收藏、最近使用、快捷键、编辑器展示），不改写 Rune 数据。"
                                }),
                        ),
                )
                .child(
                    div().flex_shrink_0().child(
                        Button::new("settings-import-rune")
                            .outline()
                            .label(if is_en { "Import" } else { "导入" })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.import_rune_prefs(window, cx);
                            })),
                    ),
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
        .rounded(px(12.))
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
        .text_size(gpui::rems(14.0 / 15.0))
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
    // 六项编辑器展示开关均已接入 GPUI 文本编辑器并支持运行时热更新。
    let toggles: [(&'static str, &'static str, bool, bool); 6] = [
        (
            "bracketPairColorization",
            "settings.editor_bracketPairColorization",
            display.bracket_pair_colorization,
            true,
        ),
        (
            "stickyScroll",
            "settings.editor_stickyScroll",
            display.sticky_scroll,
            true,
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
        ("minimap", "settings.editor_minimap", display.minimap, true),
        ("hover", "settings.editor_hover", display.hover, true),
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
                        .text_size(gpui::rems(14.0 / 15.0))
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
                .text_size(gpui::rems(11.0 / 15.0))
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
        .child(
            Input::new(shell.json_indent_input())
                .small()
                .w(px(120.))
                .aria_label(i18n::t(lang, "settings.json_indent")),
        )
        .children(shell.settings_error().map(|error| {
            div()
                .text_size(gpui::rems(12.0 / 15.0))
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
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.foreground)
                .child(i18n::t(lang, label_key)),
        );
        // 与 Tauri 一致:搜索快捷键暂未接线,标签旁给出「暂未生效」徽标。
        if key == "search" {
            label_row = label_row.child(
                div()
                    .px(px(4.))
                    .py(px(1.))
                    .rounded(px(6.))
                    .bg(theme.muted)
                    .text_size(gpui::rems(11.0 / 15.0))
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
                            .text_size(gpui::rems(14.0 / 15.0))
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
                                if capturing {
                                    this.cancel_shortcut_capture(cx);
                                } else {
                                    this.begin_shortcut_capture(key, cx);
                                }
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
                                .rounded(px(6.))
                                .hover(move |style| style.bg(theme.accent))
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
        .text_size(gpui::rems(13.0 / 15.0))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme.muted_foreground)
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
            .text_size(gpui::rems(14.0 / 15.0))
            .text_color(theme.foreground)
            .child(label),
    );
    if !hint.is_empty() {
        text = text.child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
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
        .rounded(px(6.))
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
        .rounded(px(6.))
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
                        .text_size(gpui::rems(14.0 / 15.0))
                        .text_color(theme.foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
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
