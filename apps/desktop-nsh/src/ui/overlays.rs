//! 全局浮层：命令面板、全局搜索、设置、关于；以及扩展页、历史页、Toast。

use nsh_core::{geometry::px, prelude::*};

use crate::catalog::{self, Category};
use crate::i18n::{self, Lang, tr};
use crate::icons;
use crate::state::{self, Overlay, ShellState, ToastKind};
use crate::theme::{self, PaletteId, Theme};
use crate::tokens;
use crate::ui::kit;

/* ------------------------------- 浮层宿主 ------------------------------- */

pub fn overlay_layer() -> AnyElement {
    let state = state::shell();
    let Some(overlay) = state.overlay else {
        return view().into_element();
    };
    let t = theme::theme();
    let scrim = if t.dark {
        nsh_core::element::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.45,
        }
    } else {
        nsh_core::element::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.28,
        }
    };
    let card: AnyElement = match overlay {
        Overlay::Palette => palette_modal(&t),
        Overlay::Search => search_modal(&t),
        Overlay::Settings => settings_modal(&t, &state),
        Overlay::About => about_modal(&t),
        Overlay::Update => update_modal(&t, &state),
    };
    view()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .w_full()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim)
        .child(card)
        .into_element()
}

pub fn toast_layer() -> AnyElement {
    let state = state::shell();
    let t = theme::theme();
    let mut layer = view()
        .absolute()
        .right(px(tokens::SPACE_XL))
        .bottom(px(tokens::SPACE_XL))
        .flex()
        .flex_col()
        .items_end()
        .gap(px(tokens::SPACE_MD));
    for toast in state.toasts {
        let (icon, color) = match toast.kind {
            ToastKind::Info => ("info", t.primary),
            ToastKind::Success => ("check", t.success),
            ToastKind::Error => ("alert", t.destructive),
        };
        let id = toast.id;
        layer = layer.child(
            nsh_base::button()
                .max_w(px(380.))
                .min_h(px(44.))
                .px(px(tokens::SPACE_XL))
                .py(px(tokens::SPACE_MD))
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_MD))
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(t.border)
                .bg(t.popover)
                .shadow_lg()
                .on_press(move || state::dismiss_toast(id))
                .child(icons::icon(icon, tokens::ICON_MD, color))
                .child(
                    text(toast.message)
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.foreground),
                )
                .child(icons::icon("x", tokens::ICON_SM, t.muted_foreground)),
        );
    }
    layer.into_element()
}

/* ------------------------------- 命令面板 ------------------------------- */

fn palette_modal(t: &Theme) -> AnyElement {
    let state = state::shell();
    let query = state.palette_query.trim().to_owned();
    let mut results = view()
        .flex()
        .flex_col()
        .gap(px(2.))
        .py(px(tokens::SPACE_XS));
    let mut count = 0_usize;

    let actions: [(&str, &str, fn()); 5] = [
        ("house", tr("首页"), state::show_welcome),
        ("history", tr("历史"), state::show_history),
        ("puzzle", tr("扩展"), state::show_extensions),
        ("settings", tr("设置"), || {
            state::open_overlay(Overlay::Settings)
        }),
        ("info", tr("关于"), || state::open_overlay(Overlay::About)),
    ];
    for (icon, label, action) in actions {
        if !query.is_empty() && !label.to_lowercase().contains(&query.to_lowercase()) {
            continue;
        }
        count += 1;
        results = results.child(action_row(t, icon, label, None, action));
    }

    for entry in catalog::search(&state.palette_query) {
        if count >= 20 {
            break;
        }
        count += 1;
        let id = entry.id;
        results = results.child(action_row(
            t,
            entry.icon,
            catalog::display_name(entry),
            Some(catalog::display_description(entry)),
            move || state::open_tool(id),
        ));
    }

    if count == 0 {
        results = results.child(
            text(tr("chrome.sidebar.search_empty"))
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground)
                .px(px(tokens::SPACE_LG))
                .py(px(tokens::SPACE_XL)),
        );
    }

    kit::dialog_card(tokens::PALETTE_WIDTH)
        .child(
            view().p(px(tokens::SPACE_LG)).flex_shrink_0().child(
                kit::text_field()
                    .w_full()
                    .h(px(36.))
                    .value(move || state::shell().palette_query)
                    .on_change(|value: &str| state::set_palette_query(value))
                    .on_submit(|_: &str| submit_palette())
                    .placeholder(tr("搜索工具、设置与页面"))
                    .label(tr("命令面板")),
            ),
        )
        .child(kit::divider())
        .child(scroll().max_h(px(420.)).child(results))
        .child(kit::divider())
        .child(footer_hint(t, "Ctrl K", tr("命令面板")))
        .into_element()
}

fn submit_palette() {
    state::submit_palette_cursor();
}

fn action_row(
    t: &Theme,
    icon: &'static str,
    label: &'static str,
    description: Option<&'static str>,
    action: impl Fn() + 'static,
) -> AnyElement {
    action_row_selected(t, icon, label, description, action, false)
}

fn action_row_selected(
    t: &Theme,
    icon: &'static str,
    label: &'static str,
    description: Option<&'static str>,
    action: impl Fn() + 'static,
    selected: bool,
) -> AnyElement {
    let hover = if selected {
        theme::mix(t.muted, t.primary, 0.12)
    } else {
        t.muted
    };
    let mut left = view()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            text(label)
                .text_size(px(tokens::FONT_BODY))
                .text_color(t.foreground)
                .truncate(),
        );
    if let Some(description) = description {
        left = left.child(
            text(description)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .truncate(),
        );
    }
    nsh_base::button()
        .w_full()
        .min_h(px(if description.is_some() { 46. } else { 34. }))
        .px(px(tokens::SPACE_LG))
        .py(px(tokens::SPACE_XS))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .text_color(t.foreground)
        .hover(move |s| s.bg(hover))
        .on_press(move || action())
        .child(icons::icon(icon, tokens::ICON_MD, t.muted_foreground))
        .child(left)
        .into_element()
}

fn footer_hint(t: &Theme, key: &'static str, label: &'static str) -> impl IntoElement {
    view()
        .h(px(36.))
        .px(px(tokens::SPACE_LG))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .text_size(px(tokens::FONT_CAPTION))
        .text_color(t.muted_foreground)
        .child(
            view()
                .px(px(6.))
                .py(px(2.))
                .rounded(px(tokens::RADIUS_XS))
                .bg(t.muted)
                .font_family(tokens::FONT_MONO_FAMILY)
                .child(text(key)),
        )
        .child(text(label))
}

/* ------------------------------- 全局搜索 ------------------------------- */

fn search_modal(t: &Theme) -> AnyElement {
    let state = state::shell();
    let query = state.global_query.trim().to_owned();
    let results = catalog::search(&query);
    let result_count = results.len();
    let mode_options = [
        ("feature", tr("chrome.search_dialog.mode_feature")),
        ("text", tr("chrome.search_dialog.mode_text")),
    ];
    let mut list = view()
        .flex()
        .flex_col()
        .gap(px(2.))
        .py(px(tokens::SPACE_XS));
    if results.is_empty() {
        list = list.child(
            text(tr("chrome.search_dialog.no_matches"))
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground)
                .px(px(tokens::SPACE_LG))
                .py(px(tokens::SPACE_XXL)),
        );
    } else {
        let mut shown = 0_usize;
        for entry in results {
            if shown >= 18 {
                break;
            }
            let selected = shown == state.search_cursor;
            let id = entry.id;
            list = list.child(action_row_selected(
                t,
                entry.icon,
                catalog::display_name(entry),
                Some(catalog::display_description(entry)),
                move || state::open_tool(id),
                selected,
            ));
            shown += 1;
        }
    }
    kit::dialog_card(620.)
        .child(
            view()
                .p(px(tokens::SPACE_LG))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(tokens::SPACE_MD))
                .child(
                    kit::text_field()
                        .w_full()
                        .h(px(36.))
                        .value(move || state::shell().global_query)
                        .on_change(|value: &str| state::set_global_query(value))
                        .on_submit(|_: &str| state::submit_search_cursor())
                        .placeholder(format!(
                            "{} · {}",
                            tr("chrome.search_dialog.placeholder_global"),
                            tr("chrome.search_dialog.mode_feature")
                        ))
                        .label(tr("chrome.search_dialog.aria_global")),
                )
                .child(
                    view()
                        .flex()
                        .items_center()
                        .gap(px(tokens::SPACE_MD))
                        .child(kit::segmented(&mode_options, "feature", |_| {}))
                        .child(
                            text(format!(
                                "{} {}",
                                result_count,
                                tr("chrome.search_dialog.group_tool")
                            ))
                            .text_size(px(tokens::FONT_CAPTION))
                            .text_color(t.muted_foreground),
                        ),
                ),
        )
        .child(kit::divider())
        .child(scroll().max_h(px(420.)).child(list))
        .child(kit::divider())
        .child(footer_hint(t, "Ctrl Shift F", tr("搜索工具、设置与页面")))
        .into_element()
}

/* ------------------------------- 设置 ------------------------------- */

fn settings_modal(t: &Theme, state: &ShellState) -> AnyElement {
    let sections: [(&str, &str, &str); 4] = [
        ("theme", "palette", tr("settings.theme_title")),
        ("font", "type", tr("settings.font_title")),
        ("general", "sliders", tr("settings.general_title")),
        ("about", "info", tr("chrome.about.nav_info")),
    ];
    let mut nav = view()
        .w(px(200.))
        .flex_shrink_0()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(tokens::SPACE_MD))
        .border_r_1()
        .border_r_color(t.border)
        .bg(t.muted);
    for (id, icon, label) in sections {
        let active = state.settings_section == id;
        let bg = if active { t.card } else { kit::transparent() };
        let fg = if active {
            t.primary
        } else {
            t.muted_foreground
        };
        nav = nav.child(
            nsh_base::button()
                .w_full()
                .h(px(34.))
                .px(px(tokens::SPACE_MD))
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_MD))
                .rounded(px(tokens::RADIUS_SM))
                .bg(bg)
                .text_color(fg)
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_size(px(tokens::FONT_SMALL))
                .hover(move |s| s.bg(t.card))
                .on_press(move || state::set_settings_section(id))
                .child(icons::icon(icon, tokens::ICON_MD, fg))
                .child(text(label)),
        );
    }

    let content = match state.settings_section.as_str() {
        "font" => settings_font(t),
        "general" => settings_general(t),
        "about" => settings_about(t),
        _ => settings_theme(t, state),
    };

    kit::dialog_card(880.)
        .h(px(600.))
        .child(
            view()
                .h(px(48.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_MD))
                .px(px(tokens::SPACE_XL))
                .border_b_1()
                .border_b_color(t.border)
                .child(
                    text(tr("设置"))
                        .flex_1()
                        .text_size(px(tokens::FONT_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground),
                )
                .child(
                    nsh_base::button()
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(tokens::RADIUS_SM))
                        .hover(move |s| s.bg(t.muted))
                        .accessibility_label(tr("关闭"))
                        .on_press(state::close_overlay)
                        .child(icons::icon("x", tokens::ICON_MD, t.muted_foreground)),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_h_0()
                .flex()
                .child(nav)
                .child(scroll().flex_1().min_h_0().child(content)),
        )
        .into_element()
}

fn settings_theme(t: &Theme, state: &ShellState) -> AnyElement {
    let mut grid = view()
        .w_full()
        .grid()
        .grid_cols(if state::window_width() >= 900. { 4 } else { 2 })
        .gap(px(tokens::SPACE_MD));
    let current = PaletteId::parse(&state.palette);
    for palette in PaletteId::ALL {
        let active = palette == current;
        let preview = Theme::resolve(palette, t.dark, None);
        let label = i18n::pick(palette.label_zh(), palette.label_en());
        let border = if active { t.primary } else { t.border };
        grid = grid.child(
            nsh_base::button()
                .h(px(72.))
                .flex()
                .flex_col()
                .items_start()
                .justify_between()
                .p(px(tokens::SPACE_MD))
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(border)
                .bg(t.card)
                .hover(move |s| s.bg(t.muted))
                .on_press(move || state::set_palette(palette.as_str()))
                .child(
                    view()
                        .w_full()
                        .h(px(28.))
                        .flex()
                        .rounded(px(tokens::RADIUS_XS))
                        .overflow_hidden()
                        .border_1()
                        .border_color(preview.border)
                        .child(view().flex_1().h_full().bg(preview.sidebar))
                        .child(view().flex_1().h_full().bg(preview.background))
                        .child(view().w(px(18.)).h_full().bg(preview.primary)),
                )
                .child(
                    view()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            text(label)
                                .text_size(px(tokens::FONT_SMALL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.foreground),
                        )
                        .child(if active {
                            icons::icon("check", tokens::ICON_SM, t.primary)
                        } else {
                            icons::icon("circle", tokens::ICON_SM, t.muted_foreground)
                        }),
                ),
        );
    }

    let mode_now = match state.theme_mode.as_str() {
        "light" => "light",
        "dark" => "dark",
        _ => "system",
    };
    let mode_options = [
        ("system", tr("跟随系统")),
        ("light", tr("浅色")),
        ("dark", tr("深色")),
    ];
    let mut body = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_XL))
        .p(px(tokens::SPACE_XL))
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(kit::section_title(tr("settings.theme_title")))
                .child(
                    text(tr("settings.theme_desc"))
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground),
                ),
        )
        .child(grid)
        .child(kit::preference_row(
            tr("settings.theme_mode"),
            None,
            kit::segmented(&mode_options, mode_now, |value| {
                state::set_theme_mode(value)
            }),
        ))
        .child(kit::preference_row(
            tr("settings.accent_label"),
            Some(tr("settings.accent_hint")),
            fine_input(
                &state.custom_accent,
                tr("settings.accent_placeholder"),
                |value| state::set_custom_accent(value.to_owned()),
            ),
        ));
    if state.palette == "custom" {
        body = body.child(
            text(tr("settings.accent_invalid"))
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground),
        );
    }
    body.into_element()
}

fn fine_input(
    value: &str,
    placeholder: &'static str,
    on_change: impl Fn(&str) + 'static,
) -> impl IntoElement {
    let initial = value.to_owned();
    kit::small_text_field()
        .w(px(220.))
        .value(initial)
        .on_change(move |next: &str| on_change(next))
        .placeholder(placeholder)
}

fn settings_font(t: &Theme) -> AnyElement {
    let state = state::shell();
    let is_en = i18n::current() == Lang::EnUs;
    let language = if is_en { "en" } else { "zh" };
    let mut body = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_MD))
        .p(px(tokens::SPACE_XL))
        .child(kit::section_title(tr("settings.font_title")))
        .child(
            text(tr("settings.font_desc"))
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground),
        )
        .child(
            view()
                .p(px(tokens::SPACE_LG))
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(t.border)
                .bg(t.card)
                .flex()
                .flex_col()
                .gap(px(tokens::SPACE_SM))
                .child(
                    text("界面字体预览：Qraft 本地优先的开发者工具箱 0123456789")
                        .text_size(px(tokens::FONT_SUBTITLE))
                        .text_color(t.foreground),
                )
                .child(
                    text("let qraft = \"Native Shell 0.10\";")
                        .font_family(tokens::FONT_MONO_FAMILY)
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground),
                ),
        )
        .child(kit::preference_row(
            tr("settings.language_label"),
            None,
            kit::segmented(
                &[("zh", "简体中文"), ("en", "English")],
                language,
                |value| {
                    state::set_language(if value == "en" {
                        Lang::EnUs
                    } else {
                        Lang::ZhCn
                    });
                },
            ),
        ))
        .child(kit::preference_row(
            tr("界面缩放"),
            Some(tr("字号档位")),
            kit::segmented(
                &[
                    ("compact", tr("紧凑")),
                    ("standard", tr("标准")),
                    ("large", tr("较大")),
                    ("xlarge", tr("特大")),
                ],
                state.font_scale.as_str(),
                |value| state::set_font_scale(value),
            ),
        ))
        .child(kit::preference_row(
            tr("减少动效"),
            Some(tr("settings.font_mono_hint")),
            kit::switch(state.animations, tr("减少动效"), |enabled| {
                state::set_animations(enabled);
            }),
        ));
    let font_inputs = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_SM))
        .child(kit::preference_row(
            tr("settings.font_ui_label"),
            Some(tr("settings.font_ui_default")),
            kit::small_text_field()
                .w(px(240.))
                .value(state.font_ui.clone())
                .on_change(|value: &str| state::set_font_ui(value))
                .placeholder(tr("settings.font_ui_default")),
        ))
        .child(kit::preference_row(
            tr("settings.font_mono_label"),
            Some(tr("settings.font_mono_default")),
            kit::small_text_field()
                .w(px(240.))
                .value(state.font_mono.clone())
                .on_change(|value: &str| state::set_font_mono(value))
                .placeholder(tr("settings.font_mono_default")),
        ));
    body = body.child(font_inputs);
    body.into_element()
}

fn settings_general(t: &Theme) -> AnyElement {
    let (dir, history, prefs) = state::data_paths();
    let rows = [
        (tr("配置目录"), dir),
        (tr("历史文件"), history),
        (tr("偏好文件"), prefs),
    ];
    let mut body = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_MD))
        .p(px(tokens::SPACE_XL))
        .child(kit::section_title(tr("settings.general_title")))
        .child(
            text(tr("chrome.about.cap_data_body"))
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground),
        );
    for (label, value) in rows {
        body = body.child(
            view()
                .p(px(tokens::SPACE_LG))
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(t.border)
                .bg(t.card)
                .flex()
                .flex_col()
                .gap(px(tokens::SPACE_XS))
                .child(
                    text(label)
                        .text_size(px(tokens::FONT_CAPTION))
                        .text_color(t.muted_foreground),
                )
                .child(
                    text(value)
                        .font_family(tokens::FONT_MONO_FAMILY)
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.foreground),
                ),
        );
    }
    body = body.child(
        view()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_MD))
            .child(
                kit::button()
                    .on_press(|| match state::clear_history() {
                        Ok(()) => state::toast(ToastKind::Success, tr("历史已清空")),
                        Err(error) => state::toast(ToastKind::Error, error),
                    })
                    .child(text(tr("chrome.history.clear"))),
            )
            .child(
                kit::button()
                    .on_press(state::check_update)
                    .child(text(tr("检查更新"))),
            )
            .child(
                text(tr("本地优先，无遥测"))
                    .text_size(px(tokens::FONT_CAPTION))
                    .text_color(t.muted_foreground),
            ),
    );
    let registered = crate::file_assoc::is_registered();
    body = body.child(
        view()
            .flex()
            .flex_col()
            .gap(px(tokens::SPACE_SM))
            .p(px(tokens::SPACE_LG))
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .bg(t.card)
            .child(
                text(format!(
                    "{}: {}",
                    tr("文件关联"),
                    if registered {
                        tr("已注册")
                    } else {
                        tr("未注册")
                    }
                ))
                .text_size(px(tokens::FONT_SMALL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.foreground),
            )
            .child(
                text(tr(
                    "仅写入当前用户 HKCU\\Software\\Classes，不抢占默认打开方式，可随时撤销",
                ))
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground),
            )
            .child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_MD))
                    .child(
                        kit::button()
                            .on_press(|| {
                                let exe = match std::env::current_exe() {
                                    Ok(exe) => exe,
                                    Err(error) => {
                                        state::toast(ToastKind::Error, error.to_string());
                                        return;
                                    }
                                };
                                match crate::file_assoc::register(&exe) {
                                    Ok(()) => {
                                        state::toast(ToastKind::Success, tr("已注册文件关联"))
                                    }
                                    Err(error) => state::toast(ToastKind::Error, error),
                                }
                            })
                            .child(text(tr("注册文件关联"))),
                    )
                    .child(
                        kit::button()
                            .on_press(|| match crate::file_assoc::unregister() {
                                Ok(()) => state::toast(ToastKind::Success, tr("已撤销文件关联")),
                                Err(error) => state::toast(ToastKind::Error, error),
                            })
                            .child(text(tr("撤销文件关联"))),
                    ),
            ),
    );
    body.into_element()
}

fn settings_about(t: &Theme) -> AnyElement {
    view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_LG))
        .p(px(tokens::SPACE_XL))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_LG))
                .child(icons::icon("logo", 48., t.primary))
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            text("Qraft")
                                .text_size(px(tokens::FONT_PAGE))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.foreground),
                        )
                        .child(
                            text(format!(
                                "{} {} · {}",
                                tr("版本"),
                                env!("CARGO_PKG_VERSION"),
                                tr("Native Shell 0.10 · 无 WebView · 单进程")
                            ))
                            .text_size(px(tokens::FONT_SMALL))
                            .text_color(t.muted_foreground),
                        ),
                ),
        )
        .child(kit::divider())
        .child(
            text(tr("本地优先，无遥测"))
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground),
        )
        .child(
            kit::button()
                .self_start()
                .on_press(|| state::open_overlay(Overlay::About))
                .child(text(tr("关于"))),
        )
        .into_element()
}

/* ------------------------------- 更新弹窗 ------------------------------- */

fn update_modal(t: &Theme, state: &ShellState) -> AnyElement {
    let current = env!("CARGO_PKG_VERSION");
    let mut body = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_LG))
        .p(px(tokens::SPACE_XL))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_MD))
                .child(icons::icon("refresh", tokens::ICON_LG, t.primary))
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            text(tr("检查更新"))
                                .text_size(px(tokens::FONT_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.foreground),
                        )
                        .child(
                            text(format!("{} v{current}", tr("当前版本")))
                                .text_size(px(tokens::FONT_SMALL))
                                .text_color(t.muted_foreground),
                        ),
                ),
        );
    match &state.update_state {
        state::UpdateState::Idle | state::UpdateState::Checking => {
            body = body.child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_MD))
                    .child(icons::icon("loader", tokens::ICON_MD, t.primary))
                    .child(
                        text(tr("正在检查更新…"))
                            .text_size(px(tokens::FONT_BODY))
                            .text_color(t.muted_foreground),
                    ),
            );
        }
        state::UpdateState::Latest(message) => {
            body = body.child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_MD))
                    .child(icons::icon("check", tokens::ICON_MD, t.success))
                    .child(
                        text(message.clone())
                            .text_size(px(tokens::FONT_BODY))
                            .text_color(t.foreground),
                    ),
            );
        }
        state::UpdateState::Available { message, notes } => {
            body = body.child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_MD))
                    .child(icons::icon("download", tokens::ICON_MD, t.primary))
                    .child(
                        text(message.clone())
                            .text_size(px(tokens::FONT_BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.foreground),
                    ),
            );
            if !notes.trim().is_empty() {
                body = body.child(
                    view()
                        .w_full()
                        .max_h(px(180.))
                        .p(px(tokens::SPACE_MD))
                        .rounded(px(tokens::RADIUS_MD))
                        .border_1()
                        .border_color(t.border)
                        .bg(t.muted)
                        .child(
                            scroll().max_h(px(164.)).child(
                                text(notes.clone())
                                    .text_size(px(tokens::FONT_SMALL))
                                    .text_color(t.foreground),
                            ),
                        ),
                );
            }
            body = body.child(
                kit::button()
                    .on_press(|| {
                        drop(nsh_core::element::open_url(
                            "https://github.com/mecoren/qraft/releases/latest",
                        ));
                    })
                    .child(icons::icon("external-link", tokens::ICON_SM, t.foreground))
                    .child(text(tr("打开发布页"))),
            );
        }
        state::UpdateState::Error(error) => {
            body = body.child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_MD))
                    .child(icons::icon("alert", tokens::ICON_MD, t.destructive))
                    .child(
                        text(error.clone())
                            .text_size(px(tokens::FONT_SMALL))
                            .text_color(t.destructive),
                    ),
            );
        }
    }
    body = body.child(
        view()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_MD))
            .child(
                kit::primary_button()
                    .on_press(state::check_update)
                    .child(text(tr("重新检查"))),
            )
            .child(
                kit::button()
                    .on_press(state::close_overlay)
                    .child(text(tr("关闭"))),
            )
            .child(view().flex_1())
            .child(
                text(tr("仅访问 GitHub Releases latest.json"))
                    .text_size(px(tokens::FONT_CAPTION))
                    .text_color(t.muted_foreground),
            ),
    );
    kit::dialog_card(520.)
        .child(
            view()
                .h(px(48.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_MD))
                .px(px(tokens::SPACE_XL))
                .border_b_1()
                .border_b_color(t.border)
                .child(
                    text(tr("检查更新"))
                        .flex_1()
                        .text_size(px(tokens::FONT_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground),
                )
                .child(
                    nsh_base::button()
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(tokens::RADIUS_SM))
                        .hover(move |s| s.bg(t.muted))
                        .accessibility_label(tr("关闭"))
                        .on_press(state::close_overlay)
                        .child(icons::icon("x", tokens::ICON_MD, t.muted_foreground)),
                ),
        )
        .child(body)
        .into_element()
}

/* ------------------------------- 关于 ------------------------------- */

fn about_modal(t: &Theme) -> AnyElement {
    let info_rows = [
        (tr("chrome.about.item_name"), "Qraft".to_owned()),
        (
            tr("chrome.about.item_version"),
            format!("v{}", env!("CARGO_PKG_VERSION")),
        ),
        (
            tr("chrome.about.item_ui_framework"),
            "Native Shell (nsh) 0.10.0 + nsh Kit".to_owned(),
        ),
        (
            tr("chrome.about.item_stack"),
            "Rust · Win32 · Direct2D · DirectWrite · 无 WebView".to_owned(),
        ),
        (
            tr("settings.language_label"),
            i18n::pick("简体中文", "English").to_owned(),
        ),
    ];
    let mut body = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_LG))
        .p(px(tokens::SPACE_XL));
    body = body.child(
        view()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_LG))
            .child(icons::icon("logo", 52., t.primary))
            .child(
                view()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        text("Qraft")
                            .text_size(px(tokens::FONT_PAGE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(t.foreground),
                    )
                    .child(
                        text(format!(
                            "{} · {}",
                            tr("Native Shell 0.10 · 无 WebView · 单进程"),
                            tr("工具目录与 GPUI / Tauri 同源")
                        ))
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground),
                    ),
            ),
    );
    body = body.child(
        view()
            .flex()
            .flex_col()
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .bg(t.card)
            .children(info_rows.into_iter().map(|(label, value)| {
                view()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(tokens::SPACE_LG))
                    .px(px(tokens::SPACE_LG))
                    .py(px(10.))
                    .border_b_1()
                    .border_b_color(t.border)
                    .child(
                        text(label)
                            .text_size(px(tokens::FONT_SMALL))
                            .text_color(t.muted_foreground),
                    )
                    .child(
                        text(value)
                            .text_size(px(tokens::FONT_SMALL))
                            .text_color(t.foreground),
                    )
            })),
    );
    body = body.child(
        text(tr("chrome.about.cap_data_body"))
            .text_size(px(tokens::FONT_SMALL))
            .text_color(t.muted_foreground),
    );
    body = body.child(
        view()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_MD))
            .child(
                kit::button()
                    .on_press(|| {
                        drop(nsh_core::element::open_url(
                            "https://github.com/mecoren/qraft",
                        ));
                    })
                    .child(text(tr("项目主页"))),
            )
            .child(
                kit::button()
                    .on_press(|| {
                        drop(nsh_core::element::open_url("https://nsh.dev"));
                    })
                    .child(text("Native Shell")),
            ),
    );
    kit::dialog_card(720.)
        .child(
            view()
                .h(px(48.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_MD))
                .px(px(tokens::SPACE_XL))
                .border_b_1()
                .border_b_color(t.border)
                .child(
                    text(tr("关于"))
                        .flex_1()
                        .text_size(px(tokens::FONT_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground),
                )
                .child(
                    nsh_base::button()
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(tokens::RADIUS_SM))
                        .hover(move |s| s.bg(t.muted))
                        .accessibility_label(tr("chrome.about.close_aria"))
                        .on_press(state::close_overlay)
                        .child(icons::icon("x", tokens::ICON_MD, t.muted_foreground)),
                ),
        )
        .child(scroll().flex_1().min_h_0().child(body))
        .into_element()
}

/* ------------------------------- 扩展页 ------------------------------- */

pub fn extensions_page() -> AnyElement {
    let t = theme::theme();
    let count = catalog::visible_tools().count().to_string();
    let summary = crate::i18n::tr_fmt("extensions.builtin_summary", &[count.as_str()]);

    let mut rows = view().flex().flex_col();
    for category in Category::ALL {
        let tools = catalog::by_category(*category);
        if tools.is_empty() {
            continue;
        }
        let group = crate::i18n::tr_fmt("extensions.group_count", &[&tools.len().to_string()]);
        rows = rows.child(
            view()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_LG))
                .py(px(10.))
                .px(px(tokens::SPACE_LG))
                .border_b_1()
                .border_b_color(t.border)
                .child(icons::icon(
                    category.icon(),
                    tokens::ICON_MD,
                    t.muted_foreground,
                ))
                .child(
                    text(catalog::display_category_label(*category))
                        .flex_1()
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.foreground),
                )
                .child(
                    text(group)
                        .text_size(px(tokens::FONT_CAPTION))
                        .text_color(t.muted_foreground),
                ),
        );
    }

    let inner = view()
        .w_full()
        .max_w(px(768.))
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_XL))
        .p(px(tokens::SPACE_XL))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_LG))
                .child(
                    view()
                        .w(px(40.))
                        .h(px(40.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(tokens::RADIUS_MD))
                        .border_1()
                        .border_color(t.border)
                        .bg(t.card)
                        .child(icons::icon("puzzle", tokens::ICON_LG, t.foreground)),
                )
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            text(tr("extensions.title"))
                                .text_size(px(tokens::FONT_PAGE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.foreground),
                        )
                        .child(
                            text(tr("extensions.subtitle"))
                                .text_size(px(tokens::FONT_SMALL))
                                .text_color(t.muted_foreground),
                        ),
                ),
        )
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(tokens::SPACE_MD))
                .p(px(tokens::SPACE_XL))
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(t.border)
                .bg(t.card)
                .child(
                    text(tr("extensions.builtin_title"))
                        .text_size(px(tokens::FONT_SUBTITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground),
                )
                .child(
                    text(summary)
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground),
                )
                .child(rows),
        )
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(tokens::SPACE_SM))
                .p(px(tokens::SPACE_XL))
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(t.border)
                .child(
                    text(tr("extensions.thirdparty_title"))
                        .text_size(px(tokens::FONT_SUBTITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground),
                )
                .child(
                    text(tr("extensions.thirdparty_desc"))
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground),
                ),
        );
    view()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .justify_center()
        .child(scroll().flex_1().min_h_0().child(inner))
        .into_element()
}

/* ------------------------------- 历史页 ------------------------------- */

pub fn history_page() -> AnyElement {
    let t = theme::theme();
    let rows = state::history_rows(200);
    let count = rows.len();

    let mut header = view()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .px(px(tokens::SPACE_XL))
        .py(px(tokens::SPACE_MD))
        .border_b_1()
        .border_b_color(t.border)
        .child(
            text(tr("chrome.history.title"))
                .flex_1()
                .text_size(px(tokens::FONT_SUBTITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.foreground),
        );
    if count > 0 {
        header = header.child(
            kit::ghost_button()
                .h(px(28.))
                .on_press(|| match state::clear_history() {
                    Ok(()) => state::toast(ToastKind::Success, tr("历史已清空")),
                    Err(error) => state::toast(ToastKind::Error, error),
                })
                .child(icons::icon("trash", tokens::ICON_SM, t.muted_foreground))
                .child(text(tr("chrome.history.clear"))),
        );
    }

    let body: AnyElement = if rows.is_empty() {
        kit::empty_state("history", tr("chrome.history.empty"), None).into_element()
    } else {
        let mut list = view().flex().flex_col();
        for row in rows {
            let tool_id = row
                .get("tool_id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_owned();
            let summary = row
                .get("input_summary")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .replace('\n', " ");
            let timestamp = row
                .get("timestamp")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            let duration = row
                .get("duration_ms")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            let entry = catalog::find(&tool_id);
            let name = entry.map_or_else(
                || tool_id.clone(),
                |entry| catalog::display_name(entry).to_owned(),
            );
            let icon = entry.map_or("file", |entry| entry.icon);
            let open_id = tool_id.clone();
            let time = format_history_time(timestamp);
            let meta = format!("{time} · {duration} ms");
            let hover = t.muted;
            list = list.child(
                nsh_base::button()
                    .w_full()
                    .min_h(px(56.))
                    .px(px(tokens::SPACE_XL))
                    .py(px(tokens::SPACE_MD))
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_LG))
                    .border_b_1()
                    .border_b_color(t.border)
                    .bg(kit::transparent())
                    .text_color(t.foreground)
                    .hover(move |s| s.bg(hover))
                    .on_press(move || {
                        if !open_id.is_empty() {
                            state::open_tool(&open_id);
                        }
                    })
                    .child(
                        view()
                            .w(px(32.))
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .rounded(px(tokens::RADIUS_SM))
                            .bg(t.muted)
                            .child(icons::icon(icon, tokens::ICON_MD, t.primary)),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                text(name)
                                    .text_size(px(tokens::FONT_BODY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.foreground)
                                    .truncate(),
                            )
                            .child(
                                text(summary)
                                    .text_size(px(tokens::FONT_CAPTION))
                                    .text_color(t.muted_foreground)
                                    .truncate(),
                            ),
                    )
                    .child(
                        text(meta)
                            .text_size(px(tokens::FONT_CAPTION))
                            .font_family(tokens::FONT_MONO_FAMILY)
                            .text_color(t.muted_foreground),
                    ),
            );
        }
        scroll().flex_1().min_h_0().child(list).into_element()
    };
    view()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
        .into_element()
}

fn format_history_time(timestamp_ms: u64) -> String {
    if timestamp_ms == 0 {
        return "-".to_owned();
    }
    let seconds = timestamp_ms / 1000;
    // 只做本地时区格式化需要 chrono；这里用 Unix 时间简化为 UTC 显示避免额外依赖。
    let dt = chrono::DateTime::from_timestamp(i64::try_from(seconds).unwrap_or(0), 0);
    dt.map_or_else(
        || timestamp_ms.to_string(),
        |dt| dt.format("%m-%d %H:%M").to_string(),
    )
}
