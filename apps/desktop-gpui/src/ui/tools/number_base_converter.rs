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

/// 输入进制下拉项：常见进制用名称，其余用「N 进制」。
fn base_option_label(lang: Lang, base: u32) -> String {
    match base {
        2 | 8 | 10 | 16 => base_label(base, lang).to_string(),
        other => i18n::t_with(
            lang,
            "tools.number_base_converter.base_n",
            &[("base", &other.to_string())],
        ),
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
        let bases: Vec<String> = (2..=36u32)
            .map(|base| base_option_label(lang, base))
            .collect();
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
                    vec![
                        i18n::t(lang, "tools.number_base_converter.bit_width_none").to_string(),
                        "8 bit".to_string(),
                        "16 bit".to_string(),
                        "32 bit".to_string(),
                        "64 bit".to_string(),
                    ],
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
            .selected_index(cx)
            .map_or(10, |index| {
                u32::try_from(index.row).map_or(10, |row| row.saturating_add(2))
            })
    }

    fn selected_width(&self, cx: &gpui::App) -> u32 {
        self.width
            .read(cx)
            .selected_value()
            .map(|value| value.trim_end_matches(" bit"))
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
                // 错误时四行结果保持可见并以「-」占位（错误文案挂在输入框下方）。
                self.results = placeholder_results(i18n::current());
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

        // 区块标题对齐 Tauri 的 h2（text-body-sm semibold），不再用 26px 面板标题栏。
        let mut input_section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(section_heading(
                i18n::t(lang, "tools.number_base_converter.input_title"),
                cx,
            ))
            .child(Input::new(&self.input).w_full().min_h(px(36.)));
        // 错误只显示在输入下方：结果四行继续可见并显示「-」。
        if let Some(error) = self.error.as_ref() {
            input_section = input_section.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.danger)
                    .child(error.clone()),
            );
        }

        let all_text = if self.error.is_none()
            && self.results.iter().any(|(_, value)| value.as_str() != "-")
        {
            Some(
                self.results
                    .iter()
                    .map(|(_, value)| value.clone())
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        } else {
            None
        };
        let mut result_section = div().flex().flex_col().gap(px(8.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(section_heading(
                    i18n::t(lang, "tools.number_base_converter.result_title"),
                    cx,
                ))
                .children(all_text.map(|text| {
                    config::header_action(
                        "nb-copy",
                        i18n::t(lang, "chrome.copy"),
                        Some("copy"),
                        cx,
                        cx.listener(move |_, _, _, cx| {
                            crate::ui::toast_bus::copy(text.clone(), cx);
                        }),
                    )
                })),
        );
        for (index, (label, value)) in self.results.iter().enumerate() {
            let copy_text = value.clone();
            result_section = result_section.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .px(px(16.))
                    .py(px(10.))
                    .child(
                        div()
                            .w(px(64.))
                            .flex_shrink_0()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(gpui::rems(1.0))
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
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(move |style| style.bg(theme.accent))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                crate::ui::toast_bus::copy(copy_text.clone(), cx);
                            }))
                            .child(
                                gpui::component::Icon::empty()
                                    .path(crate::ui::icon_path("copy"))
                                    .size(px(13.))
                                    .text_color(theme.muted_foreground),
                            ),
                    ),
            );
        }
        // 位宽溢出提示跟在结果行之后，与结果同处一个滚动区。
        if let Some(note) = self.note.as_ref() {
            result_section = result_section.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.warning)
                    .child(note.clone()),
            );
        }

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
            .child(
                div()
                    .id("nb-content")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(12.))
                    .p(px(12.))
                    .overflow_y_scroll()
                    .child(input_section)
                    .child(result_section),
            )
            .into_any_element()
    }
}

/// 区块标题：13px semibold（对应 Tauri `text-body-sm font-semibold` 的 h2）。
fn section_heading(text: &'static str, cx: &gpui::App) -> gpui::AnyElement {
    div()
        .text_size(gpui::rems(1.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(text)
        .into_any_element()
}
