//! 进制转换器（M3）：2..=36 任意精度、位宽与分组格式。

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::number_base::{BASES, format, overflow, parse};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 结果的四种目标进制（与 Tauri 的四行结果一致）。
fn base_label(target: u32, lang: Lang) -> &'static str {
    match target {
        2 => i18n::t(lang, "tools.number_base_converter.base_binary"),
        8 => i18n::t(lang, "tools.number_base_converter.base_octal"),
        10 => i18n::t(lang, "tools.number_base_converter.base_decimal"),
        _ => i18n::t(lang, "tools.number_base_converter.base_hex"),
    }
}

/// 空输入时的四行占位（Tauri 显示 "-" 而非空面板）。
fn placeholder_results(lang: Lang) -> Vec<(String, String)> {
    BASES
        .iter()
        .map(|target| (base_label(*target, lang).to_string(), "-".to_string()))
        .collect()
}

pub struct NumberBaseView {
    input_base: gpui::Entity<SelectState<SearchableVec<String>>>,
    width: gpui::Entity<SelectState<SearchableVec<String>>>,
    input: gpui::Entity<InputState>,
    results: Vec<(String, String)>,
    grouped: bool,
    error: Option<String>,
    note: Option<String>,
    _subs: Vec<Subscription>,
}

impl NumberBaseView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let bases: Vec<String> = (2..=36).map(|base| base.to_string()).collect();
        let input_base = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(bases),
                Some(IndexPath::default().row(8)),
                window,
                cx,
            )
        });
        let width = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(
                    vec!["0", "8", "16", "32", "64"]
                        .into_iter()
                        .map(str::to_string)
                        .collect::<Vec<_>>(),
                ),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(i18n::t(
                lang,
                "tools.number_base_converter.placeholder_default",
            ))
        });
        // Tauri 版随输入 / 进制 / 位宽 / 分组实时重算；这里订阅控件变化。
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.number_base_mut()
                {
                    view.run(cx);
                }
            },
        );
        let base_sub = cx.subscribe_in(
            &input_base,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<String>>,
             _window,
             cx| {
                if let Some(view) = this.number_base_mut() {
                    view.run(cx);
                }
            },
        );
        let width_sub = cx.subscribe_in(
            &width,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<String>>,
             _window,
             cx| {
                if let Some(view) = this.number_base_mut() {
                    view.run(cx);
                }
            },
        );
        Self {
            input_base,
            width,
            input,
            results: placeholder_results(lang),
            grouped: true,
            error: None,
            note: None,
            _subs: vec![input_sub, base_sub, width_sub],
        }
    }

    fn selected_base(&self, cx: &gpui::App) -> u32 {
        self.input_base
            .read(cx)
            .selected_value()
            .and_then(|value| value.parse().ok())
            .unwrap_or(10)
    }

    fn selected_width(&self, cx: &gpui::App) -> u32 {
        self.width
            .read(cx)
            .selected_value()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    pub fn run(&mut self, cx: &mut Context<ToolView>) {
        self.error = None;
        self.note = None;
        let base = self.selected_base(cx);
        let width = self.selected_width(cx);
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.results = placeholder_results(i18n::current());
            cx.notify();
            return;
        }
        match parse(&text, base) {
            Ok(value) => {
                let mut results = Vec::new();
                for target in BASES {
                    let formatted = format(&value, *target, self.grouped, width);
                    results.push((
                        base_label(*target, i18n::current()).to_string(),
                        formatted,
                    ));
                    if *target != 10 && overflow(&value, width) {
                        self.note = Some(i18n::t_with(
                            i18n::current(),
                            "tools.number_base_converter.overflow_note",
                            &[("width", &width.to_string())],
                        ));
                    }
                }
                self.results = results;
            }
            Err(error) => {
                let message = if error.base > 0 {
                    i18n::t_with(i18n::current(), error.key, &[("base", &error.base.to_string())])
                } else {
                    i18n::t(i18n::current(), error.key).to_string()
                };
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.number_base_converter.input_base"),
                None,
                Select::new(&self.input_base)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.number_base_converter.bit_width"),
                None,
                Select::new(&self.width)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.number_base_converter.caption_grouping"),
                None,
                Switch::new("nb-grouped")
                    .checked(self.grouped)
                    .label(i18n::t(lang, "tools.number_base_converter.group_formatted"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.number_base_mut() {
                            view.grouped = *checked;
                            view.run(cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        let input_header = config::pane_header(
            i18n::t(lang, "tools.number_base_converter.input_title").to_string(),
            Vec::new(),
            theme.border,
            theme.popover,
        );
        let input_pane = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(input_header)
            .child(
                div()
                    .p(px(8.))
                    .child(Input::new(&self.input).small().w_full()),
            );

        let actions = vec![
            config::header_action(
                "nb-copy",
                i18n::t(lang, "tools.number_base_converter.copy_all"),
                Some("copy"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.number_base_mut() {
                        let value = view
                            .results
                            .iter()
                            .map(|(label, value)| format!("{label}: {value}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }),
            ),
        ];
        let output_header = config::pane_header(
            i18n::t(lang, "tools.number_base_converter.result_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let body = self.error.as_ref().map_or_else(
            || {
                div()
                    .id("nb-results")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .p(px(8.))
                    .children(self.results.iter().enumerate().map(|(index, (label, value))| {
                        let copy_text = value.clone();
                        div()
                            .id(gpui::SharedString::from(format!("nb-result-{index}")))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .rounded(px(5.))
                            .px(px(10.))
                            .py(px(8.))
                            .child(
                                div()
                                    .w(px(72.))
                                    .flex_shrink_0()
                                    .text_size(px(11.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme.muted_foreground)
                                    .child(label.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(px(13.))
                                    .text_color(theme.foreground)
                                    .child(value.clone()),
                            )
                            .child(
                                div()
                                    .id(gpui::SharedString::from(format!("nb-copy-{index}")))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(22.))
                                    .rounded(px(4.))
                                    .cursor_pointer()
                                    .hover(move |style| style.bg(theme.secondary))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            copy_text.clone(),
                                        ));
                                    }))
                                    .child(
                                        gpui::component::Icon::empty()
                                            .path(crate::ui::icon_path("copy"))
                                            .size(px(13.))
                                            .text_color(theme.muted_foreground),
                                    ),
                            )
                    }))
                    .into_any_element()
            },
            |error| config::error_banner(error, cx),
        );
        let note = self.note.as_ref().map_or_else(
            || div().into_any_element(),
            |note| {
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(note.clone())
                    .into_any_element()
            },
        );

        div()
            .id("number-base-converter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.number_base_converter.section_hint"),
                rows,
                cx,
            ))
            .child(input_pane)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(output_header)
                    .child(body)
                    .child(note),
            )
            .into_any_element()
    }
}
