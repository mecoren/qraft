//! `NanoID` 生成器（M3）：拒绝采样算法与 TS 版同语义。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::nanoid::{DEFAULT_ALPHABET, DEFAULT_SIZE, generate, validate_alphabet};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct NanoidGeneratorView {
    alphabet: gpui::Entity<InputState>,
    size: gpui::Entity<InputState>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
}

impl NanoidGeneratorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let alphabet = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(DEFAULT_ALPHABET)
                .default_value(DEFAULT_ALPHABET)
        });
        let size = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("21")
                .default_value("21")
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("5")
                .default_value("5")
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.nanoid_generator.section_hint"))
        });
        Self {
            alphabet,
            size,
            count,
            output,
        }
    }

    fn alphabet_value(&self, cx: &gpui::App) -> String {
        self.alphabet.read(cx).value().to_string()
    }

    pub fn generate(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let alphabet = self.alphabet_value(cx);
        if !validate_alphabet(&alphabet) {
            return;
        }
        let size = self
            .size
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(DEFAULT_SIZE)
            .clamp(1, 256);
        let count = self
            .count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(5)
            .clamp(1, 500);
        let lines: Vec<String> = (0..count).map(|_| generate(size, &alphabet)).collect();
        self.output.update(cx, |state, cx| {
            state.set_value(lines.join("\n"), window, cx);
        });
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let alphabet = self.alphabet_value(cx);
        let valid = validate_alphabet(&alphabet);
        let alphabet_hint = if valid {
            i18n::t(lang, "tools.nanoid_generator.alphabet_hint")
        } else {
            i18n::t(lang, "tools.nanoid_generator.alphabet_invalid")
        };

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.nanoid_generator.count"),
                None,
                Input::new(&self.count)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.nanoid_generator.size"),
                None,
                Input::new(&self.size).small().w(px(96.)).into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.nanoid_generator.alphabet"),
                None,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(Input::new(&self.alphabet).small().w_full())
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(if valid {
                                theme.muted_foreground
                            } else {
                                theme.danger
                            })
                            .child(alphabet_hint),
                    )
                    .into_any_element(),
                cx,
            ),
        ];

        let actions = vec![
            Button::new("nanoid-generate")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.nanoid_generator.generate"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.nanoid_mut() {
                        view.generate(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("nanoid-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.nanoid_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        let header = config::pane_header(
            i18n::t(lang, "tools.nanoid_generator.generate").to_string(),
            actions,
            theme.border,
            theme.popover,
        );

        div()
            .id("nanoid-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.nanoid_generator.section_hint"),
                rows,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(Textarea::new(&self.output).readonly(true).h_full().w_full()),
                    ),
            )
            .into_any_element()
    }
}
