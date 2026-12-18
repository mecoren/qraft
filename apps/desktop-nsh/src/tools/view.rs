//! 统一工具面板：头部 + caption 配置栏 + 执行条 + 左右分栏输入 / 输出。

use nsh_base::{h_resizable, resizable_panel};
use nsh_core::{
    element::{FileDropEvent, Interactive},
    geometry::px,
    prelude::*,
};

use crate::catalog;
use crate::files;
use crate::i18n::{self, tr};
use crate::icons;
use crate::state;
use crate::theme::{self, Theme};
use crate::tokens;
use crate::tools::ui as tool_ui;
use crate::tools::{self, spec};
use crate::ui::kit;

pub fn render(entry: &'static catalog::Entry) -> AnyElement {
    match spec::workspace_kind(entry.id) {
        spec::WorkspaceKind::TextEditor => return crate::tools::editor_ws::render(entry),
        spec::WorkspaceKind::Markdown => return crate::tools::markdown_ws::render(entry),
        spec::WorkspaceKind::Pdf => return crate::tools::pdf_ws::render(entry),
        spec::WorkspaceKind::Office => return crate::tools::office_ws::render(entry),
        spec::WorkspaceKind::Generic => {}
    }
    render_generic(entry)
}

fn render_generic(entry: &'static catalog::Entry) -> AnyElement {
    let t = theme::theme();
    let spec = spec::spec(entry.id);
    let session = tools::session(entry.id);

    let drag_id = entry.id;
    let mut card = kit::card()
        .flex_1()
        .min_h(px(0.))
        .on_file_drop(move |event: &FileDropEvent| {
            if let Some(path) = files::dropped_paths(event).into_iter().next() {
                if files::tool_accepts_file(drag_id, &path) {
                    tools::load_input_file(drag_id, path);
                } else {
                    files::open_path(path);
                }
            }
        })
        .child(tool_ui::header(entry, &t, None))
        .child(dynamic(move || {
            let spec = spec::spec(entry.id);
            let session = tools::session(entry.id);
            toolbar(entry.id, &spec, &session, &theme::theme())
        }));
    if !spec.options.is_empty() {
        card = card.child(config_area(entry.id, &spec, &session, &t));
    }
    card.child(workspace(entry.id, &spec, &session, &t))
        .into_element()
}

fn toolbar(
    id: &'static str,
    spec: &spec::ToolSpec,
    session: &tools::ToolSession,
    t: &Theme,
) -> AnyElement {
    let status = if session.running {
        tr("运行中…").to_owned()
    } else if let Some(error) = &session.error {
        format!("{}: {}", tr("错误"), first_line(error))
    } else if session.elapsed_ms > 0.0 {
        format!("{} · {:.2} ms", tr("就绪"), session.elapsed_ms)
    } else {
        tr("就绪").to_owned()
    };
    let status_color = if session.error.is_some() {
        t.destructive
    } else {
        t.muted_foreground
    };
    let run_label = i18n::pick(spec.run_label, "Run");
    view()
        .h(px(40.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .px(px(tokens::SPACE_LG))
        .border_b_1()
        .border_b_color(t.border)
        .child(
            kit::primary_button()
                .h(px(28.))
                .px(px(12.))
                .disabled(session.running)
                .on_press(move || tools::run(id))
                .child(icons::icon("play", tokens::ICON_SM, t.primary_foreground))
                .child(text(run_label)),
        )
        .child(
            kit::ghost_button()
                .h(px(28.))
                .px(px(8.))
                .on_press(move || tools::clear_input(id))
                .child(text(tr("清空"))),
        )
        .child(
            kit::ghost_button()
                .h(px(28.))
                .px(px(8.))
                .on_press(move || tools::clear_output(id))
                .child(text(tr("清空输出"))),
        )
        .child(
            kit::ghost_button()
                .h(px(28.))
                .px(px(8.))
                .on_press(move || tools::fill_sample(id))
                .child(text(tr("样例"))),
        )
        .child(view().flex_1())
        .child(
            text(status)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(status_color)
                .font_family(tokens::FONT_MONO_FAMILY)
                .truncate(),
        )
        .into_element()
}

fn config_area(
    id: &'static str,
    spec: &spec::ToolSpec,
    session: &tools::ToolSession,
    t: &Theme,
) -> AnyElement {
    let mut rows = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_SM))
        .px(px(tokens::SPACE_LG))
        .py(px(tokens::SPACE_MD));
    let _ = session;
    for option in &spec.options {
        rows = rows.child(config_row(id, *option, t));
    }
    view()
        .flex_shrink_0()
        .w_full()
        .max_h(px(240.))
        .overflow_hidden()
        .border_b_1()
        .border_b_color(t.border)
        .child(scroll().w_full().child(rows))
        .into_element()
}

fn config_row(id: &'static str, option: spec::Opt, t: &Theme) -> AnyElement {
    let control: AnyElement = match option.kind {
        spec::OptKind::Text { placeholder } => {
            let default = option.default.to_owned();
            kit::small_text_field()
                .w(px(220.))
                .value(move || {
                    tools::session(id)
                        .params
                        .get(option.key)
                        .cloned()
                        .unwrap_or_else(|| default.clone())
                })
                .on_change(move |next: &str| tools::set_param(id, option.key, next))
                .placeholder(tr(placeholder))
                .into_element()
        }
        spec::OptKind::Seg(choices) => dynamic(move || {
            let value = tools::session(id)
                .params
                .get(option.key)
                .cloned()
                .unwrap_or_else(|| option.default.to_owned());
            let labels: Vec<(&'static str, &'static str)> = choices
                .iter()
                .map(|choice| (choice.value, i18n::pick(choice.zh, choice.en)))
                .collect();
            kit::segmented(&labels, &value, move |selected| {
                tools::set_param(id, option.key, selected)
            })
            .into_element()
        }),
        spec::OptKind::Choice(choices) => dynamic(move || {
            let t = theme::theme();
            let value = tools::session(id)
                .params
                .get(option.key)
                .cloned()
                .unwrap_or_else(|| option.default.to_owned());
            let mut chips = view().flex().flex_wrap().gap(px(tokens::SPACE_XS));
            for choice in choices {
                let selected = value == choice.value;
                let bg = if selected {
                    t.sidebar_accent
                } else {
                    crate::ui::kit::transparent()
                };
                let fg = if selected { t.foreground } else { t.ink_2 };
                chips = chips.child(
                    nsh_base::button()
                        .h(px(26.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(tokens::RADIUS_SM))
                        .border_1()
                        .border_color(if selected {
                            t.card_hover_border()
                        } else {
                            t.border
                        })
                        .bg(bg)
                        .text_size(px(tokens::FONT_CAPTION))
                        .font_weight(if selected {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(fg)
                        .hover(move |s| s.bg(t.accent))
                        .on_press(move || tools::set_param(id, option.key, choice.value))
                        .child(text(i18n::pick(choice.zh, choice.en))),
                );
            }
            chips.into_element()
        }),
        spec::OptKind::Bool => dynamic(move || {
            let checked = tools::session(id)
                .params
                .get(option.key)
                .map_or(option.default == "true", |value| value == "true");
            kit::switch(checked, tr(option.label), move |enabled| {
                tools::set_param(id, option.key, if enabled { "true" } else { "false" });
            })
            .into_element()
        }),
    };
    view()
        .w_full()
        .flex()
        .items_start()
        .gap(px(tokens::SPACE_MD))
        .child(
            view().w(px(96.)).flex_shrink_0().pt(px(5.)).child(
                text(tr(option.label))
                    .text_size(px(tokens::FONT_SMALL))
                    .text_color(t.muted_foreground),
            ),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .items_center()
                .min_h(px(28.))
                .child(control),
        )
        .into_element()
}

fn workspace(
    id: &'static str,
    spec: &spec::ToolSpec,
    session: &tools::ToolSession,
    t: &Theme,
) -> AnyElement {
    let half = ((state::content_width() - tokens::TOOL_PANEL_PX * 2.) / 2.).max(180.);
    let left = input_panel(id, spec, session, t);
    let right = output_panel(id, spec, t);
    h_resizable()
        .handle_class("w-[2px] bg-transparent")
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .child(
            resizable_panel()
                .size(px(half))
                .min_size(px(180.))
                .child(left),
        )
        .child(resizable_panel().child(right))
        .into_element()
}

fn panel_header(title: &'static str, trailing: Option<AnyElement>, t: &Theme) -> AnyElement {
    let mut bar = view()
        .h(px(28.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(tokens::SPACE_SM))
        .border_b_1()
        .border_b_color(t.input)
        .px(px(tokens::SPACE_SM))
        .child(
            text(title)
                .flex_1()
                .min_w(px(0.))
                .text_size(px(tokens::FONT_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.foreground)
                .truncate(),
        );
    if let Some(trailing) = trailing {
        bar = bar.child(trailing);
    }
    bar.into_element()
}

pub fn pick_input_file(id: &'static str) {
    if spec::input_kind(id) == spec::InputKind::Folder {
        files::choose_folder(move |path| tools::load_input_file(id, path));
    } else {
        let (name, extensions) = spec::file_filters(id);
        files::choose_files("打开文件", name, extensions, false, move |paths| {
            if let Some(path) = paths.into_iter().next() {
                tools::load_input_file(id, path);
            }
        });
    }
}

fn input_panel(
    id: &'static str,
    spec: &spec::ToolSpec,
    session: &tools::ToolSession,
    t: &Theme,
) -> AnyElement {
    let _ = session;
    let area = kit::code_area()
        .w_full()
        .h_full()
        .flex_1()
        .min_h(px(0.))
        .value(move || tools::session(id).input)
        .on_change(move |value: &str| tools::set_input(id, value))
        .on_submit(move |_: &str| tools::run(id))
        .placeholder(tr(spec.placeholder));
    let kind = spec::input_kind(id);
    let mut input_actions = view().flex().items_center().gap(px(tokens::SPACE_SM));
    if kind != spec::InputKind::Text {
        let label = if kind == spec::InputKind::Folder {
            tr("选择文件夹")
        } else {
            tr("选择文件")
        };
        let hover_bg = t.accent;
        input_actions = input_actions.child(
            nsh_base::button()
                .h(px(22.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_XS))
                .rounded(px(tokens::RADIUS_XS))
                .bg(kit::transparent())
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .hover(move |s| s.bg(hover_bg))
                .on_press(move || pick_input_file(id))
                .child(icons::icon(
                    "folder-open",
                    tokens::ICON_XS,
                    t.muted_foreground,
                ))
                .child(text(label)),
        );
    }
    input_actions = input_actions.child(
        text(move || {
            let input = tools::session(id).input;
            format!(
                "{} {} · {} {}",
                input.chars().count(),
                tr("字符"),
                input.lines().count(),
                tr("行")
            )
        })
        .text_size(px(tokens::FONT_MICRO))
        .font_family(crate::state::font_mono_family())
        .text_color(t.muted_foreground)
        .into_element(),
    );
    view()
        .w_full()
        .h_full()
        .min_h(px(0.))
        .min_w(px(0.))
        .flex()
        .flex_col()
        .border_r_1()
        .border_r_color(t.border)
        .child(panel_header(
            tr(spec.input_label),
            Some(input_actions.into_element()),
            t,
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .p(px(tokens::SPACE_SM))
                .child(area),
        )
        .into_element()
}

fn output_panel(id: &'static str, spec: &spec::ToolSpec, t: &Theme) -> AnyElement {
    let copy_bg = t.accent;
    let copy = nsh_base::button()
        .h(px(22.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_XS))
        .rounded(px(tokens::RADIUS_XS))
        .bg(kit::transparent())
        .text_size(px(tokens::FONT_CAPTION))
        .text_color(t.muted_foreground)
        .hover(move |s| s.bg(copy_bg))
        .on_press(move || tools::copy_output(id))
        .child(icons::icon("copy", tokens::ICON_XS, t.muted_foreground))
        .child(text(tr("复制结果")))
        .into_element();
    let save = nsh_base::button()
        .h(px(22.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_XS))
        .rounded(px(tokens::RADIUS_XS))
        .bg(kit::transparent())
        .text_size(px(tokens::FONT_CAPTION))
        .text_color(t.muted_foreground)
        .hover(move |s| s.bg(copy_bg))
        .on_press(move || tools::save_output(id))
        .child(icons::icon("save", tokens::ICON_XS, t.muted_foreground))
        .child(text(tr("保存结果")))
        .into_element();
    let output_actions = view()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_XS))
        .child(save)
        .child(copy)
        .into_element();
    let session = tools::session(id);
    let preview = if spec::previews_image(id) && !session.output.is_empty() {
        crate::image_preview::decode_preview_output(id, &session.output)
    } else {
        None
    };
    let preview_element: Option<AnyElement> = preview.map(|img| {
        let width = f32::from(u16::try_from(img.width).unwrap_or(u16::MAX));
        let height = f32::from(u16::try_from(img.height).unwrap_or(u16::MAX));
        let max_w = 360.0_f32;
        let max_h = 200.0_f32;
        let scale = (max_w / width).min(max_h / height).min(1.0);
        let (w, h) = ((width * scale).max(16.0), (height * scale).max(16.0));
        view()
            .w_full()
            .h(px(max_h + 24.0))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(tokens::SPACE_XS))
            .p(px(tokens::SPACE_SM))
            .border_b_1()
            .border_b_color(t.border)
            .bg(t.muted)
            .child(
                nsh_core::element::image(img.source())
                    .w(px(w))
                    .h(px(h))
                    .rounded(px(tokens::RADIUS_SM)),
            )
            .child(
                text(format!(
                    "{}×{} · {}",
                    img.width,
                    img.height,
                    crate::tools::format_bytes(img.encoded_len as u64)
                ))
                .text_size(px(tokens::FONT_MICRO))
                .font_family(crate::state::font_mono_family())
                .text_color(t.muted_foreground),
            )
            .into_element()
    });
    let value = move || {
        let session = tools::session(id);
        if let Some(error) = session.error {
            format!("{}: {error}", tr("错误"))
        } else if session.running {
            tr("运行中…").to_owned()
        } else if session.output.is_empty() {
            String::new()
        } else {
            session.output
        }
    };
    let area = kit::output_area()
        .w_full()
        .h_full()
        .flex_1()
        .min_h(px(0.))
        .value(value)
        .placeholder(tr("结果会显示在这里"));
    view()
        .w_full()
        .h_full()
        .min_h(px(0.))
        .min_w(px(0.))
        .flex()
        .flex_col()
        .child(panel_header(tr(spec.output_label), Some(output_actions), t))
        .children(preview_element)
        .child(
            view()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .p(px(tokens::SPACE_SM))
                .child(area),
        )
        .into_element()
}

fn first_line(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or(text)
        .chars()
        .take(80)
        .collect()
}
