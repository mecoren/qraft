//! 进制转换器（M3）：2..=36 任意精度、位宽与分组格式。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::number_base::{BASES, format, overflow, parse};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct NumberBaseView {
    input_base: gpui::Entity<SelectState<SearchableVec<String>>>,
    width: gpui::Entity<SelectState<SearchableVec<String>>>,
    input: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
    grouped: bool,
    error: Option<String>,
    note: Option<String>,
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
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.number_base_converter.result_title"))
        });
        Self {
            input_base,
            width,
            input,
            output,
            grouped: false,
            error: None,
            note: None,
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

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.note = None;
        let base = self.selected_base(cx);
        let width = self.selected_width(cx);
        let text = self.input.read(cx).value().to_string();
        match parse(&text, base) {
            Ok(value) => {
                let mut lines = Vec::new();
                for target in BASES {
                    let formatted = format(&value, *target, self.grouped, width);
                    let label = match target {
                        2 => i18n::t(Lang::ZhCn, "tools.number_base_converter.base_binary"),
                        8 => i18n::t(Lang::ZhCn, "tools.number_base_converter.base_octal"),
                        10 => i18n::t(Lang::ZhCn, "tools.number_base_converter.base_decimal"),
                        _ => i18n::t(Lang::ZhCn, "tools.number_base_converter.base_hex"),
                    };
                    lines.push(format!("{label}: {formatted}"));
                    if *target != 10 && overflow(&value, width) {
                        self.note = Some(i18n::t_with(
                            Lang::ZhCn,
                            "tools.number_base_converter.overflow_note",
                            &[("width", &width.to_string())],
                        ));
                    }
                }
                self.output.update(cx, |state, cx| {
                    state.set_value(lines.join("\n"), window, cx);
                });
            }
            Err(error) => {
                let message = if error.base > 0 {
                    i18n::t_with(Lang::ZhCn, error.key, &[("base", &error.base.to_string())])
                } else {
                    i18n::t(Lang::ZhCn, error.key).to_string()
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
                            cx.notify();
                        }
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
            Button::new("nb-run")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.number_base_converter.convert"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.number_base_mut() {
                        view.run(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("nb-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.number_base_converter.copy_all"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.number_base_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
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
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Textarea::new(&self.output).readonly(true).h_full().w_full())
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
